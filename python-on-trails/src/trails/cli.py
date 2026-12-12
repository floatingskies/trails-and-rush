"""``trails`` — command line entry point."""

from __future__ import annotations

import argparse
import sys
from pathlib import Path

from . import TrailsError, __version__, scaffold, server
from .site import Site


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(
        prog="trails",
        description="Python on Trails — websites built with convention over configuration",
    )
    parser.add_argument("--version", action="version", version=f"%(prog)s {__version__}")
    subparsers = parser.add_subparsers(dest="command", required=True)

    init = subparsers.add_parser("init", help="Create a new site with a working example")
    init.add_argument("name", help="Directory name of the new site")
    init.add_argument("--force", action="store_true", help="Write into a non-empty directory")

    # `generate` and its short alias `g` behave the same.
    for name in ("generate", "g"):
        generate = subparsers.add_parser(
            name, help="Create a controller, a view and a route"
        )
        targets = generate.add_subparsers(dest="target", required=True)

        page = targets.add_parser("page", help="controller + view + [[routes]] entry")
        page.add_argument("name")
        page.add_argument("--force", action="store_true")

        collection = targets.add_parser(
            "collection",
            help="model + content directory + index and show views + routes",
        )
        collection.add_argument("name")
        collection.add_argument("--force", action="store_true")

    serve_parser = subparsers.add_parser("serve", help="Start the development server")
    serve_parser.add_argument("-p", "--port", type=int, default=4000)
    serve_parser.add_argument(
        "--base-url", dest="base_url", metavar="PATH", help="Simulate a subpath, for example /my-repo"
    )

    build = subparsers.add_parser("build", help="Build the static site into dist/")
    build.add_argument(
        "--base-url",
        dest="base_url",
        metavar="PATH",
        help="Override base_url from config/routes.toml, for example /my-repo",
    )
    return parser


def main(argv: list[str] | None = None) -> int:
    args = build_parser().parse_args(argv)
    cwd = Path.cwd()

    try:
        if args.command == "init":
            files = scaffold.init(cwd, args.name, force=args.force)
            print(f"Created site `{args.name}` with {len(files)} files:")
            for path in files:
                print(f"  {args.name}/{path}")
            print()
            print("Next steps:")
            print(f"  cd {args.name}")
            print("  trails serve       # http://127.0.0.1:4000")
            print("  trails build       # static site in dist/")

        elif args.command in ("generate", "g"):
            if args.target == "page":
                files = scaffold.generate_page(cwd, args.name, force=args.force)
                print(f"Generated page `/{args.name}`:")
            else:
                files = scaffold.generate_collection(cwd, args.name, force=args.force)
                print(
                    f"Generated collection `{args.name}` "
                    f"(routes /{args.name} and /{args.name}/:slug):"
                )
            for path in files:
                print(f"  {path}")

        elif args.command == "serve":
            server.serve(cwd, port=args.port, base_url=args.base_url)

        elif args.command == "build":
            site = Site.load(cwd)
            report = site.build(args.base_url)
            for warning in report.warnings:
                print(f"warning: {warning}", file=sys.stderr)
            print(
                f"Built {report.pages} HTML pages into dist/ "
                f"(base_url = {report.base_url})"
            )
            for path in report.files:
                print(f"  dist/{path}")
            print()
            print("Upload `dist/` to any static host, or push to run CI.")

    except TrailsError as error:
        print(f"error: {error}", file=sys.stderr)
        return 1

    return 0


if __name__ == "__main__":  # pragma: no cover
    sys.exit(main())
