"""``trails serve`` — development server with live rendering.

Every request renders through the same code path as ``trails build``, so the
preview and the static output cannot drift apart. ``--base-url`` simulates the
subpath used by GitHub Pages and GitLab Pages.
"""

from __future__ import annotations

import mimetypes
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from urllib.parse import urlsplit

from . import TrailsError
from .site import Site
from .urls import join_url, normalize_base

mimetypes.add_type("text/javascript", ".js")
mimetypes.add_type("font/woff2", ".woff2")
mimetypes.add_type("image/svg+xml", ".svg")

# The development server listens on localhost only. These headers keep a page
# opened from it from being framed, sniffed or cached, even if a template
# forgets them. They are not needed in dist/: static hosts set their own.
SECURITY_HEADERS = (
    ("X-Content-Type-Options", "nosniff"),
    ("Referrer-Policy", "no-referrer"),
    ("X-Frame-Options", "SAMEORIGIN"),
    ("Cache-Control", "no-store"),
)


def serve(root: Path | str = ".", port: int = 4000, base_url: str | None = None) -> None:
    site = Site.load(root)
    base = normalize_base(base_url or site.config.base_url)
    handler = _make_handler(site, base)
    try:
        server = ThreadingHTTPServer(("127.0.0.1", port), handler)
    except OSError as error:
        raise TrailsError(f"cannot listen on 127.0.0.1:{port}: {error}") from error

    print(
        f"trails serve — http://127.0.0.1:{port}{'' if base == '/' else base}/",
        flush=True,
    )
    print(f"base_url = {base}", flush=True)
    print("live reload: on  (Ctrl+C to stop)", flush=True)
    try:
        server.serve_forever()
    except KeyboardInterrupt:
        print("\nstopped")
    finally:
        server.server_close()


def _make_handler(site: Site, base: str):
    public = site.root / "public"

    class Handler(BaseHTTPRequestHandler):
        protocol_version = "HTTP/1.1"

        def do_GET(self) -> None:  # noqa: N802 (http.server API)
            self._respond(head=False)

        def do_HEAD(self) -> None:  # noqa: N802
            self._respond(head=True)

        def _respond(self, head: bool) -> None:
            request_path = urlsplit(self.path).path

            # Simulating a subpath: `/` moves to `/my-repo/`.
            if base != "/" and request_path == "/":
                self._print_status(302)
                self.send_response(302)
                self.send_header("Location", base + "/")
                self.send_header("Content-Length", "0")
                for name, value in SECURITY_HEADERS:
                    self.send_header(name, value)
                self.end_headers()
                return

            relative = relative_path(base, request_path)

            # Dev-only endpoints: the page asks for a token, and reloads when
            # it changes. They are never part of `trails build`.
            if relative == "/__trails/live.js":
                self._send(
                    200, "text/javascript; charset=utf-8", LIVE_SCRIPT.encode(), head
                )
                return
            if relative == "/__trails/version":
                self._send(
                    200,
                    "text/plain; charset=utf-8",
                    f"{site_version(site.root)}\n".encode(),
                    head,
                )
                return

            static = _public_file(public, relative)
            if static is not None:
                body = static.read_bytes()
                content_type = mimetypes.guess_type(static.name)[0] or "application/octet-stream"
                if content_type.startswith("text/") or content_type in (
                    "application/javascript",
                    "application/json",
                    "image/svg+xml",
                ):
                    content_type += "; charset=utf-8"
                self._send(200, content_type, body, head)
                return

            try:
                page = site.render_page(relative, base)
                if page is not None:
                    self._send(
                        200,
                        "text/html; charset=utf-8",
                        inject_live_reload(page.html, base).encode("utf-8"),
                        head,
                    )
                else:
                    self._send(
                        404,
                        "text/html; charset=utf-8",
                        site.render_404(base).encode("utf-8"),
                        head,
                    )
            except TrailsError as error:
                self._send(
                    500,
                    "text/plain; charset=utf-8",
                    f"error: {error}".encode("utf-8"),
                    head,
                )

        def _send(self, status: int, content_type: str, body: bytes, head: bool) -> None:
            self._print_status(status)
            self.send_response(status)
            self.send_header("Content-Type", content_type)
            self.send_header("Content-Length", str(len(body)))
            for name, value in SECURITY_HEADERS:
                self.send_header(name, value)
            self.end_headers()
            if not head:
                self.wfile.write(body)

        def _print_status(self, status: int) -> None:
            print(f"{self.command} {self.path} → {status}", flush=True)

        def log_message(self, format: str, *args) -> None:  # noqa: A002
            """Keep the default access log quiet; we print one line per request."""

    return Handler


LIVE_SCRIPT = """(() => {
  const script = document.currentScript;
  const url = script && script.src ? new URL('version', script.src) : null;
  if (!url) return;
  let token = null;
  const tick = async () => {
    try {
      const response = await fetch(url, { cache: 'no-store' });
      const next = (await response.text()).trim();
      if (token === null) token = next;
      else if (next !== token) { location.reload(); return; }
    } catch (error) { /* server restarting: try again */ }
    setTimeout(tick, 1000);
  };
  tick();
})();
"""


def site_version(root: Path) -> str:
    """Fingerprint of the files `serve` reads, so a change can trigger a reload."""
    newest = 0
    count = 0
    for folder in ("content", "app", "config", "public"):
        base = root / folder
        if not base.is_dir():
            continue
        for path in base.rglob("*"):
            if not path.is_file():
                continue
            try:
                stat = path.stat()
            except OSError:
                continue
            newest = max(newest, stat.st_mtime_ns)
            count += 1
    return f"{newest}-{count}"


def inject_live_reload(html: str, base: str) -> str:
    """Add the reload script to a rendered page, before its closing body tag."""
    src = join_url(base, "/__trails/live.js")
    tag = f'<script src="{src}" defer></script>'
    if "</body>" in html:
        return html.replace("</body>", f"{tag}\n</body>", 1)
    return html + tag


def relative_path(base: str, path: str) -> str:
    """Map a request path to a site path.

    With a base of ``/demo``, ``/demo/about`` becomes ``/about``. The base is
    optional, so plain local links keep working in the preview. The prefix only
    matches whole segments: ``/demolition`` stays ``/demolition``.
    """
    if base == "/":
        return path
    if path == base:
        return "/"
    if path.startswith(base + "/"):
        return path[len(base) :]
    return path


def _public_file(public: Path, path: str) -> Path | None:
    relative = path.lstrip("/")
    if not relative or not public.is_dir():
        return None
    candidate = public / relative
    try:
        resolved_public = public.resolve()
        resolved = candidate.resolve()
    except OSError:
        return None
    if not resolved.is_file() or not resolved.is_relative_to(resolved_public):
        return None
    return resolved
