"""Load a site, render its routes and export ``dist/``."""

from __future__ import annotations

import shutil
from dataclasses import dataclass, field
from pathlib import Path

from . import TrailsError
from .config import (
    Controller,
    Model,
    Route,
    SiteConfig,
    load_controllers,
    load_models,
    titleize,
)
from .content import Item, markdown_to_html, read_markdown, split_front_matter
from .render import Renderer
from .urls import join_url, normalize_base


@dataclass
class Collection:
    """A loaded collection: the model plus its sorted entries."""

    name: str
    model: Model
    items: list[Item]

    def item_path(self, item: Item) -> str:
        """Url of one entry, from the model route (``/posts/:slug``)."""
        path, _missing = bind_path(self.model.url_route(self.name), item)
        return path or f"/{self.name}/{item.slug}"


@dataclass
class Rendered:
    path: str
    html: str


@dataclass
class BuildReport:
    base_url: str
    files: list[str] = field(default_factory=list)
    warnings: list[str] = field(default_factory=list)

    @property
    def pages(self) -> int:
        return sum(1 for name in self.files if name.endswith(".html"))


class Site:
    def __init__(self, root: Path | str):
        self.root = Path(root).resolve()
        routes_path = self.root / "config" / "routes.toml"
        if not routes_path.is_file():
            raise TrailsError(
                f"no `config/routes.toml` in {self.root} — run `trails init <name>` first, "
                "or run this command inside a site"
            )
        self.config = SiteConfig.load(routes_path)
        self.controllers = load_controllers(self.root / "app" / "controllers")
        self.models = load_models(self.root / "app" / "models")

    @classmethod
    def load(cls, root: Path | str = ".") -> "Site":
        return cls(root)

    # -- data -----------------------------------------------------------

    def collections(self) -> tuple[dict[str, Collection], list[str]]:
        """Load every model and its entries. Missing directories produce warnings."""
        out: dict[str, Collection] = {}
        warnings: list[str] = []
        for name, model in self.models.items():
            directory = self.root / model.source_dir(name)
            items: list[Item] = []
            if directory.is_dir():
                for path in sorted(directory.rglob("*.md")):
                    raw = path.read_text(encoding="utf-8")
                    try:
                        data, body = split_front_matter(raw)
                    except TrailsError as error:
                        raise TrailsError(f"{path}: {error}") from error
                    items.append(
                        Item(slug=path.stem, data=data, html=markdown_to_html(body))
                    )
            else:
                warnings.append(
                    f"collection `{name}`: content directory "
                    f"`{model.source_dir(name)}` does not exist"
                )
            items.sort(key=lambda item: (item.text(model.sort_by) or "", item.slug))
            if not model.ascending:
                items.reverse()
            out[name] = Collection(name=name, model=model, items=items)
        return out, warnings

    # -- rendering ------------------------------------------------------

    def render_all(self, base_url: str) -> tuple[list[Rendered], list[str]]:
        """Render every route. Returns pages and warnings; errors are fatal."""
        base = normalize_base(base_url)
        renderer = Renderer(self.root / "app" / "views", base)
        collections, warnings = self.collections()
        pages: list[Rendered] = []
        seen: set[str] = set()

        for route in self.config.routes:
            controller = self.controllers.get(route.controller)
            if controller is None:
                warnings.append(
                    f"route `{route.path}` points to the missing controller "
                    f"`app/controllers/{route.controller}.toml` — skipped"
                )
                continue

            collection = (
                collections.get(controller.collection)
                if controller.collection
                else None
            )
            if controller.collection and collection is None:
                warnings.append(
                    f"controller `{route.controller}` uses the missing model "
                    f"`app/models/{controller.collection}.toml`"
                )

            # A route marked dynamic_only depends on request data and cannot be
            # exported. Say so clearly instead of shipping a broken link.
            if controller.dynamic_only:
                warnings.append(
                    f"route `{route.path}` is marked `dynamic_only = true`: it is NOT "
                    "exported to dist/. A static host answers with 404.html for it; "
                    "`trails serve` still renders it."
                )
                continue

            params = route_params(route.path)

            if not params:
                html = self._render(renderer, route, controller, collection, None, route.path)
                if route.path in seen:
                    warnings.append(f"duplicate route `{route.path}` ignored")
                else:
                    seen.add(route.path)
                    pages.append(Rendered(path=route.path, html=html))
                continue

            if collection is None:
                warnings.append(
                    f"route `{route.path}` has parameters but controller "
                    f"`{route.controller}` has no `collection`, so it cannot be exported "
                    'statically. Add `collection = "..."` or set `dynamic_only = true`.'
                )
                continue

            for item in collection.items:
                path, missing = bind_path(route.path, item)
                if missing:
                    warnings.append(
                        f"skipped `{route.path}`: entry `{item.slug}` has no "
                        f"`{missing}` value in its front matter"
                    )
                    continue
                html = self._render(renderer, route, controller, collection, item, path)
                if path in seen:
                    warnings.append(f"duplicate output path `{path}` ignored")
                else:
                    seen.add(path)
                    pages.append(Rendered(path=path, html=html))

        return pages, warnings

    def build(self, base_url: str | None = None) -> BuildReport:
        """Build the whole static site into ``dist/``."""
        base = normalize_base(base_url or self.config.base_url)
        pages, warnings = self.render_all(base)

        dist = self.root / "dist"
        if dist.exists():
            shutil.rmtree(dist)
        dist.mkdir(parents=True)

        public = self.root / "public"
        if public.is_dir():
            shutil.copytree(public, dist, dirs_exist_ok=True)

        files: list[str] = []
        for page in pages:
            relative = output_path(page.path)
            target = dist / relative
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_text(page.html, encoding="utf-8")
            files.append(relative.as_posix())

        # GitHub Pages and GitLab Pages both serve /404.html for unknown urls.
        (dist / "404.html").write_text(self.render_404(base), encoding="utf-8")
        files.append("404.html")

        # GitHub Pages runs Jekyll unless this file exists.
        (dist / ".nojekyll").write_text("", encoding="utf-8")

        rendered_paths = {page.path for page in pages}
        for route in self.config.nav_routes():
            if route.path not in rendered_paths:
                warnings.append(
                    f"navigation route `{route.path}` was not rendered; its link will 404"
                )

        return BuildReport(base_url=base, files=sorted(files), warnings=warnings)

    def render_404(self, base_url: str) -> str:
        """Render the 404 page, using ``app/views/pages/404.html`` when it exists."""
        base = normalize_base(base_url)
        renderer = Renderer(self.root / "app" / "views", base)
        context = {
            "site": self.site_json(base),
            "page": {
                "title": "Page not found",
                "description": "",
                "path": "/404",
                "url": "/404",
            },
            "nav": self.nav_json(base, None),
            "items": [],
            "item": None,
            "collection": None,
            "content_html": "",
        }
        if renderer.has_template("pages/404.html"):
            return renderer.render("pages/404.html", context)
        return (
            f'<!doctype html><html lang="{self.config.lang}"><head><meta charset="utf-8">'
            '<meta name="viewport" content="width=device-width, initial-scale=1">'
            f"<title>Page not found · {self.config.title}</title>"
            f'<link rel="stylesheet" href="{join_url(base, "/assets/style.css")}"></head>'
            '<body><main style="max-width:40rem;margin:4rem auto;'
            'font-family:system-ui,sans-serif;padding:0 1rem">'
            "<h1>Page not found</h1><p>The page you asked for does not exist.</p>"
            f'<p><a href="{join_url(base, "/")}">Go home</a></p></main></body></html>'
        )

    def render_page(self, request_path: str, base_url: str) -> Rendered | None:
        """Render one route for the dev server. ``None`` means "not found"."""
        base = normalize_base(base_url)
        renderer = Renderer(self.root / "app" / "views", base)
        collections, _ = self.collections()
        path = normalize_request(request_path)

        for route in self.config.routes:
            controller = self.controllers.get(route.controller)
            if controller is None:
                continue
            collection = (
                collections.get(controller.collection)
                if controller.collection
                else None
            )
            params = route_params(route.path)

            if not params:
                if normalize_request(route.path) == path:
                    return Rendered(
                        path=route.path,
                        html=self._render(
                            renderer, route, controller, collection, None, route.path
                        ),
                    )
                continue

            captures = match_pattern(route.path, path)
            if captures is None or collection is None:
                continue

            item = next(
                (
                    candidate
                    for candidate in collection.items
                    if all(
                        item_field(candidate, name) == value
                        for name, value in captures
                    )
                ),
                None,
            )
            if item is not None:
                return Rendered(
                    path=path,
                    html=self._render(renderer, route, controller, collection, item, path),
                )

        return None

    def _render(
        self,
        renderer: Renderer,
        route: Route,
        controller: Controller,
        collection: Collection | None,
        item: Item | None,
        path: str,
    ) -> str:
        """Render one page of a route with its own context."""
        return renderer.render(
            controller.template,
            self.context(renderer, route, controller, collection, item, path),
        )

    # -- context --------------------------------------------------------

    def site_json(self, base: str) -> dict:
        return {
            "title": self.config.title,
            "description": self.config.description,
            "lang": self.config.lang,
            "base_url": base,
            "url": "/",
        }

    def nav_json(self, base: str, active: str | None) -> list[dict]:
        return [
            {
                "title": route.title or titleize(route.controller),
                "path": route.path,
                "url": route.path,
                "active": route.path == active,
            }
            for route in self.config.nav_routes()
        ]

    def item_json(self, item: Item, path: str) -> dict:
        data = dict(item.data)
        data["slug"] = item.slug
        # Site-relative url: templates pass it through `url()`.
        data["url"] = path
        data.setdefault("title", titleize(item.slug))
        data["summary"] = item.summary()
        return data

    def context(
        self,
        renderer: Renderer,
        route: Route,
        controller: Controller,
        collection: Collection | None,
        item: Item | None,
        rendered_path: str,
    ) -> dict:
        base = renderer.base_url

        title = (item.text("title") if item else None) or route.title or self.config.title

        description = (
            route.description
            or (item.text("summary") if item else None)
            or self.config.description
        )

        items = []
        if collection is not None:
            for entry in collection.items:
                items.append(self.item_json(entry, collection.item_path(entry)))

        # A detail page renders the Markdown body of its entry; a page can also
        # render a Markdown file named by `content` in its controller.
        if controller.content:
            content_path = self.root / controller.content
            content_html = read_markdown(content_path) if content_path.is_file() else ""
        else:
            content_html = item.html if item else ""

        collection_json = None
        if collection is not None:
            collection_json = {
                "name": collection.name,
                "title": collection.model.title or titleize(collection.name),
                "count": len(collection.items),
            }

        return {
            "site": self.site_json(base),
            "page": {
                "title": title,
                "description": description,
                "path": rendered_path,
                "url": rendered_path,
            },
            "nav": self.nav_json(base, route.path),
            "items": items,
            "item": self.item_json(item, rendered_path) if item else None,
            "collection": collection_json,
            "content_html": content_html,
        }


# -- route helpers -----------------------------------------------------


def bind_path(route: str, item: Item) -> tuple[str | None, str | None]:
    """Fill the parameters of a route with the values of one entry.

    Returns ``(path, None)`` on success, or ``(None, missing_parameter)``.
    """
    path = route
    for param in route_params(route):
        value = item_field(item, param)
        if value is None:
            return None, param
        path = path.replace(f":{param}", value)
    return path, None


def route_params(path: str) -> list[str]:
    """Parameters of a route: ``/posts/:slug`` -> ``["slug"]``."""
    return [segment[1:] for segment in path.split("/") if segment.startswith(":")]


def item_field(item: Item, name: str) -> str | None:
    """Read one front matter field, with ``slug`` always available."""
    if name == "slug":
        return item.slug
    return item.text(name)


def output_path(route_path: str) -> Path:
    """Map a route path to its file inside ``dist/``.

    ``/posts/x`` -> ``posts/x/index.html``; ``/`` -> ``index.html``.
    """
    path = route_path.split("#")[0].split("?")[0].strip("/")
    if not path:
        return Path("index.html")
    parts = path.split("/")
    for part in parts:
        if part in ("", ".", ".."):
            raise TrailsError(
                f"invalid route path `{route_path}`: it must stay inside the site"
            )
    return Path(*parts, "index.html")


def normalize_request(path: str) -> str:
    path = path.split("#")[0].split("?")[0]
    if not path.startswith("/"):
        path = "/" + path
    while len(path) > 1 and path.endswith("/"):
        path = path[:-1]
    return path


def match_pattern(pattern: str, path: str) -> list[tuple[str, str]] | None:
    """Match ``/posts/:slug`` against ``/posts/welcome`` -> ``[("slug", "welcome")]``."""
    pattern_segments = pattern.strip("/").split("/")
    path_segments = path.strip("/").split("/")
    if len(pattern_segments) != len(path_segments):
        return None
    captures: list[tuple[str, str]] = []
    for pattern_segment, path_segment in zip(pattern_segments, path_segments):
        if pattern_segment.startswith(":"):
            if not path_segment:
                return None
            captures.append((pattern_segment[1:], path_segment))
        elif pattern_segment != path_segment:
            return None
    return captures
