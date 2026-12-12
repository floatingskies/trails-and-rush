"""``trails init``, ``trails generate page`` and
``trails generate collection``.

The generated project is a plain directory tree; there is no database and no
hidden state.
"""

from __future__ import annotations

import tomllib
from pathlib import Path

from . import TrailsError
from .config import SiteConfig, titleize

SCAFFOLD_DIR = Path(__file__).parent / "scaffold"


def scaffold_files() -> list[str]:
    """Every file written by ``trails init``, as posix paths."""
    return [
        path.relative_to(SCAFFOLD_DIR).as_posix()
        for path in sorted(SCAFFOLD_DIR.rglob("*"))
        if path.is_file()
    ]


def init(parent: Path | str, name: str, force: bool = False) -> list[str]:
    """Create a new site in ``parent/name``."""
    validate_name(name)
    root = Path(parent) / name
    if root.exists() and not force:
        if any(root.iterdir()):
            raise TrailsError(
                f"`{root}` already exists and is not empty (use --force to write into it)"
            )

    title = titleize(name)
    created: list[str] = []
    for relative in scaffold_files():
        target = root / relative
        if target.exists() and not force:
            continue
        target.parent.mkdir(parents=True, exist_ok=True)
        content = (SCAFFOLD_DIR / relative).read_text(encoding="utf-8")
        content = content.replace("__SITE_NAME__", name).replace(
            "__SITE_TITLE__", title
        )
        target.write_text(content, encoding="utf-8")
        created.append(relative)

    (root / "dist").mkdir(parents=True, exist_ok=True)
    return sorted(created)


def generate_page(root: Path | str, name: str, force: bool = False) -> list[str]:
    """``generate page about`` -> controller + view + route."""
    validate_name(name)
    root = Path(root)
    require_site(root)

    controller = root / "app" / "controllers" / f"{name}.toml"
    view = root / "app" / "views" / "pages" / f"{name}.html"
    for path in (controller, view):
        if path.exists() and not force:
            raise TrailsError(f"`{path}` already exists (use --force to overwrite)")

    title = titleize(name)
    write_file(
        controller,
        f"# Controller for the route `/{name}`.\n"
        "# `template` is relative to `app/views/`.\n"
        f'template = "pages/{name}.html"\n',
    )
    write_file(
        view,
        PAGE_VIEW.replace("__TITLE__", title).replace("__NAME__", name),
    )
    append_route(root, f"/{name}", name, title, nav=True)

    return [
        f"app/controllers/{name}.toml",
        f"app/views/pages/{name}.html",
        "config/routes.toml",
    ]


def generate_collection(
    root: Path | str, name: str, force: bool = False
) -> list[str]:
    """``generate collection notes`` -> model, entries, views, controllers, routes."""
    validate_name(name)
    root = Path(root)
    require_site(root)

    title = titleize(name)
    targets = {
        "model": root / "app" / "models" / f"{name}.toml",
        "index_controller": root / "app" / "controllers" / f"{name}_index.toml",
        "show_controller": root / "app" / "controllers" / f"{name}_show.toml",
        "index_view": root / "app" / "views" / "pages" / f"{name}.html",
        "show_view": root / "app" / "views" / "pages" / f"{name}_show.html",
        "entry": root / "content" / name / f"first-{name}.md",
    }
    for path in targets.values():
        if path.exists() and not force:
            raise TrailsError(f"`{path}` already exists (use --force to overwrite)")

    write_file(
        targets["model"],
        f"# Collection model `{name}`.\n"
        f"# Entries: content/{name}/*.md (Markdown with YAML front matter).\n"
        "\n"
        f'source = "content/{name}"\n'
        f'route = "/{name}/:slug"\n'
        'sort_by = "date"\n'
        'order = "desc"\n'
        f'title = "{title}"\n',
    )
    write_file(
        targets["index_controller"],
        f"# Lists every entry of the `{name}` collection.\n"
        f'template = "pages/{name}.html"\n'
        f'collection = "{name}"\n',
    )
    write_file(
        targets["show_controller"],
        f"# Renders one entry of the `{name}` collection: /{name}/:slug\n"
        f'template = "pages/{name}_show.html"\n'
        f'collection = "{name}"\n',
    )
    write_file(
        targets["index_view"],
        COLLECTION_INDEX.replace("__TITLE__", title).replace("__NAME__", name),
    )
    write_file(targets["show_view"], COLLECTION_SHOW)
    write_file(
        targets["entry"],
        f'---\n'
        f'title: "First {title} entry"\n'
        f'date: "2026-01-01"\n'
        f'summary: "Replace this entry with your own content."\n'
        f'---\n'
        f'\n'
        f"This file lives in `content/{name}/`. The file name becomes the url:\n"
        f"`/{name}/first-{name}`.\n"
        f'\n'
        f"Add front matter keys and use them in `app/views/pages/{name}_show.html`.\n",
    )

    append_route(root, f"/{name}", f"{name}_index", title, nav=True)
    append_route(root, f"/{name}/:slug", f"{name}_show", title, nav=False)

    created = [
        path.relative_to(root).as_posix() for path in targets.values()
    ]
    created.append("config/routes.toml")
    return created


def append_route(
    root: Path | str,
    path: str,
    controller: str,
    title: str,
    nav: bool = False,
) -> bool:
    """Append a ``[[routes]]`` block unless the path is already routed."""
    root = Path(root)
    routes_path = root / "config" / "routes.toml"
    text = routes_path.read_text(encoding="utf-8")
    try:
        raw = tomllib.loads(text)
    except tomllib.TOMLDecodeError as error:
        raise TrailsError(f"config/routes.toml: {error}") from error
    if any(route.get("path") == path for route in raw.get("routes", [])):
        return False

    escaped = title.replace('"', '\\"')
    block = (
        f"\n[[routes]]\n"
        f'path = "{path}"\n'
        f'controller = "{controller}"\n'
        f'title = "{escaped}"\n'
        f"nav = {'true' if nav else 'false'}\n"
    )
    if not text.endswith("\n"):
        text += "\n"
    routes_path.write_text(text + block, encoding="utf-8")
    return True


def validate_name(name: str) -> None:
    """File names and route segments allowed for generated code."""
    valid = (
        bool(name)
        and len(name) <= 64
        and (name[0].isalpha() or name[0] == "_")
        and all(char.isascii() and (char.isalnum() or char in "-_") for char in name)
    )
    if not valid:
        raise TrailsError(
            f"invalid name `{name}`: use letters, digits, `-` or `_`, starting with a letter"
        )


def require_site(root: Path) -> None:
    if (root / "config" / "routes.toml").is_file():
        return
    raise TrailsError(
        "this directory is not a Trails site (no config/routes.toml). "
        "Run `trails init <name>` first."
    )


def write_file(path: Path, content: str) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(content, encoding="utf-8")


PAGE_VIEW = """{% extends "layouts/application.html" %}

{% block content %}
  <h1>__TITLE__</h1>
  <p>Generated by <code>trails generate page</code>. Edit it in
  <code>app/views/pages/__NAME__.html</code>.</p>
{% endblock %}
"""

COLLECTION_INDEX = """{% extends "layouts/application.html" %}

{% block content %}
  <h1>{{ collection.title }}</h1>
  <ul class="post-list">
    {% for entry in items %}
    <li>
      <a href="{{ url(entry.url) }}">{{ entry.title }}</a>
      {% if entry.date %}<time>{{ entry.date }}</time>{% endif %}
    </li>
    {% else %}
    <li>No entries yet. Add Markdown files to <code>content/__NAME__/</code>.</li>
    {% endfor %}
  </ul>
{% endblock %}
"""

COLLECTION_SHOW = """{% extends "layouts/application.html" %}

{% block content %}
  <article>
    <h1>{{ item.title }}</h1>
    {% if item.date %}<p class="meta"><time>{{ item.date }}</time></p>{% endif %}
    <div class="prose">{{ content_html | safe }}</div>
  </article>
{% endblock %}
"""
