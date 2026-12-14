"""Load a site, render its routes and export ``dist/``."""

from __future__ import annotations

import threading
import tomllib
import unicodedata
from dataclasses import dataclass, field
from html import escape as escape_xml
from pathlib import Path

from . import TrailsError
from .config import (
    Controller,
    Model,
    Route,
    SiteConfig,
    language_label,
    load_controllers,
    load_models,
    titleize,
)
from .content import Item, item_tags, markdown_to_html, read_markdown, split_front_matter
from .render import Renderer
from .urls import join_url, normalize_base


# Parsed collections, keyed by the files they come from. `trails serve` calls
# `collections()` on every request; without this cache it re-reads and re-parses
# every Markdown file each time. The cache is small and bounded on purpose.
_COLLECTION_CACHE: dict[tuple, tuple[dict[str, "Collection"], list[str]]] = {}
_COLLECTION_CACHE_LIMIT = 8
_COLLECTION_CACHE_LOCK = threading.Lock()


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
class ListPage:
    """One page of a list route: a chunk of a collection, a tag or a tag index."""

    path: str
    items: list[Item] = field(default_factory=list)
    template: str = ""
    page: int = 1
    page_count: int = 1
    page_urls: list[str] = field(default_factory=list)
    prev_url: str | None = None
    next_url: str | None = None
    tag: str | None = None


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

    def collections(
        self, include_drafts: bool = False, lang: str | None = None
    ) -> tuple[dict[str, Collection], list[str]]:
        """Load every model and its entries, in one language.

        An entry may have translated files next to it:
        ``content/posts/hello.md`` and ``content/posts/hello.en.md``. The second
        one is used when the site renders English, and the base file is the
        fallback. Entries with ``draft: true`` are skipped unless
        ``include_drafts`` is set, which the development server does.
        """
        language = lang or self.config.content_language
        key = self._collections_key(include_drafts, language)
        with _COLLECTION_CACHE_LOCK:
            cached = _COLLECTION_CACHE.get(key)
        if cached is not None:
            return cached

        out: dict[str, Collection] = {}
        warnings: list[str] = []
        for name, model in self.models.items():
            directory = self.root / model.source_dir(name)
            items: list[Item] = []
            drafts = 0
            variants: dict[str, dict[str, Item]] = {}
            if directory.is_dir():
                for path in sorted(directory.rglob("*.md")):
                    raw = path.read_text(encoding="utf-8")
                    try:
                        data, body = split_front_matter(raw)
                    except TrailsError as error:
                        raise TrailsError(f"{path}: {error}") from error
                    slug = data.get("slug")
                    if not isinstance(slug, str) or not slug.strip():
                        slug, file_lang = split_entry_language(
                            entry_slug(path, directory), self.config.language_list()
                        )
                        file_lang = file_lang or self.config.content_language
                    else:
                        file_lang = self.config.content_language
                    variants.setdefault(slug, {})[file_lang] = Item(
                        slug=slug, data=data, html=markdown_to_html(body)
                    )

                for slug, by_lang in variants.items():
                    item = (
                        by_lang.get(language)
                        or by_lang.get(self.config.content_language)
                        or next(iter(by_lang.values()))
                    )
                    if item.is_draft and not include_drafts:
                        drafts += 1
                        continue
                    item.languages = set(by_lang)
                    items.append(item)
            else:
                warnings.append(
                    f"collection `{name}`: content directory "
                    f"`{model.source_dir(name)}` does not exist"
                )
            if drafts:
                word = "entry" if drafts == 1 else "entries"
                warnings.append(
                    f"collection `{name}`: skipped {drafts} draft {word} "
                    "(`draft: true`); `trails serve` still shows them"
                )
            items.sort(key=lambda item: (item.text(model.sort_by) or "", item.slug))
            if not model.ascending:
                items.reverse()
            out[name] = Collection(name=name, model=model, items=items)

        result = (out, warnings)
        with _COLLECTION_CACHE_LOCK:
            if len(_COLLECTION_CACHE) >= _COLLECTION_CACHE_LIMIT:
                _COLLECTION_CACHE.clear()
            _COLLECTION_CACHE[key] = result
        return result

    def _collections_key(self, include_drafts: bool, lang: str) -> tuple:
        """Cache key: the model settings plus the name, mtime and size of files."""
        models = []
        for name, model in sorted(self.models.items()):
            source = model.source_dir(name)
            directory = self.root / source
            files = []
            if directory.is_dir():
                for path in sorted(directory.rglob("*.md")):
                    try:
                        stat = path.stat()
                    except OSError:
                        continue
                    files.append(
                        (path.relative_to(self.root).as_posix(), stat.st_mtime_ns, stat.st_size)
                    )
            models.append((name, source, model.sort_by, model.order, tuple(files)))
        return (str(self.root), include_drafts, lang, tuple(models))

    # -- rendering ------------------------------------------------------

    def render_all(self, base_url: str) -> tuple[list[Rendered], list[str]]:
        """Render every route, once per configured language.

        The default language keeps the plain paths; the others live under
        ``/<lang>``.
        """
        base = normalize_base(base_url)
        _, cached_warnings = self.collections()
        # Copy: this function appends its own warnings and must not edit the cache.
        warnings: list[str] = list(cached_warnings)
        pages: list[Rendered] = []
        seen: set[str] = set()

        for lang in self.config.language_list():
            collections, _ = self.collections(lang=lang)
            renderer = Renderer(self.root / "app" / "views", base, self.strings_for(lang))
            prefix = self.config.prefix(lang)
            lang_warnings: list[str] = []

            for route in self.config.routes:
                controller = self.controllers.get(route.controller)
                if controller is None:
                    lang_warnings.append(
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
                    lang_warnings.append(
                        f"controller `{route.controller}` uses the missing model "
                        f"`app/models/{controller.collection}.toml`"
                    )

                # A route marked dynamic_only depends on request data and cannot
                # be exported. Say so clearly instead of shipping a broken link.
                if controller.dynamic_only:
                    lang_warnings.append(
                        f"route `{route.path}` is marked `dynamic_only = true`: it is NOT "
                        "exported to dist/. A static host answers with 404.html for it; "
                        "`trails serve` still renders it."
                    )
                    continue

                params = route_params(route.path)

                if not params:
                    for info in self.list_pages(collection, route, controller, prefix):
                        if info.template != controller.template and not renderer.has_template(
                            info.template
                        ):
                            lang_warnings.append(
                                f"no `app/views/{info.template}` for the tag pages of "
                                f"`{route.path}` — skipped"
                            )
                            continue
                        out = info.path
                        logical = out[len(prefix) :] if prefix else out
                        html = self._render(
                            renderer,
                            route,
                            controller,
                            collection,
                            None,
                            out,
                            logical,
                            lang,
                            page_info=info,
                        )
                        if out in seen:
                            lang_warnings.append(f"duplicate output path `{out}` ignored")
                        else:
                            seen.add(out)
                            pages.append(Rendered(path=out, html=html))
                    continue

                if collection is None:
                    lang_warnings.append(
                        f"route `{route.path}` has parameters but controller "
                        f"`{route.controller}` has no `collection`, so it cannot be exported "
                        'statically. Add `collection = "..."` or set `dynamic_only = true`.'
                    )
                    continue

                for item in collection.items:
                    path, missing = bind_path(route.path, item)
                    if missing:
                        lang_warnings.append(
                            f"skipped `{route.path}`: entry `{item.slug}` has no "
                            f"`{missing}` value in its front matter"
                        )
                        continue
                    out = f"{prefix}{path}"
                    html = self._render(
                        renderer, route, controller, collection, item, out, path, lang
                    )
                    if out in seen:
                        lang_warnings.append(f"duplicate output path `{out}` ignored")
                    else:
                        seen.add(out)
                        pages.append(Rendered(path=out, html=html))

            if lang == self.config.default_language:
                warnings.extend(lang_warnings)

        return pages, warnings

    def strings_for(self, lang: str) -> dict[str, str]:
        """Translations of one language, filled in from the default language."""
        out: dict[str, str] = {}
        if lang != self.config.default_language:
            out.update(self.read_locale(self.config.default_language))
        out.update(self.read_locale(lang))
        return out

    def read_locale(self, lang: str) -> dict[str, str]:
        path = self.root / "config" / "locales" / f"{lang}.toml"
        if not path.is_file():
            return {}
        try:
            raw = tomllib.loads(path.read_text(encoding="utf-8"))
        except (OSError, tomllib.TOMLDecodeError) as error:
            raise TrailsError(f"config/locales/{lang}.toml: {error}") from error
        out: dict[str, str] = {}
        flatten_locale("", raw, out)
        return out

    def split_language(self, path: str) -> tuple[str, str]:
        """Split ``/pt/guide`` into ``("pt", "/guide")``.

        Unprefixed paths use the default language.
        """
        path = normalize_request(path)
        first, _, rest = path.strip("/").partition("/")
        if first != self.config.default_language and first in self.config.language_list():
            return first, f"/{rest}"
        return self.config.default_language, path

    def build(self, base_url: str | None = None) -> BuildReport:
        """Build the whole static site into ``dist/``."""
        base = normalize_base(base_url or self.config.base_url)
        pages, warnings = self.render_all(base)

        dist = self.root / "dist"
        dist.mkdir(parents=True, exist_ok=True)

        files: list[str] = []
        written: set[Path] = set()

        def emit(relative: Path, data: str | bytes) -> None:
            """Write one file, and leave it alone when nothing changed."""
            target = dist / relative
            payload = data.encode("utf-8") if isinstance(data, str) else data
            target.parent.mkdir(parents=True, exist_ok=True)
            written.add(target.resolve())
            try:
                if target.is_file() and target.read_bytes() == payload:
                    return
            except OSError:
                pass
            target.write_bytes(payload)

        public = self.root / "public"
        if public.is_dir():
            for path in sorted(public.rglob("*")):
                if path.is_file():
                    emit(path.relative_to(public), path.read_bytes())

        for page in pages:
            relative = output_path(page.path)
            emit(relative, page.html)
            files.append(relative.as_posix())

        # GitHub Pages and GitLab Pages both serve /404.html for unknown urls.
        emit(Path("404.html"), self.render_404(base))
        files.append("404.html")

        # GitHub Pages runs Jekyll unless this file exists.
        emit(Path(".nojekyll"), "")

        # A sitemap, a robots.txt and a feed need the absolute site address.
        # Without `url` in config/routes.toml there is nothing honest to write.
        absolute = self.config.url.rstrip("/")
        if absolute:
            emit(Path("sitemap.xml"), self.render_sitemap(absolute, pages))
            emit(
                Path("robots.txt"),
                "User-agent: *\nAllow: /\n\n" f"Sitemap: {absolute}/sitemap.xml\n",
            )
            files.extend(["robots.txt", "sitemap.xml"])
            feed = self.feed_collection()
            if feed is not None:
                emit(Path("feed.xml"), self.render_feed(absolute, feed))
                files.append("feed.xml")

        # Remove files this build did not write, then prune empty folders.
        for path in sorted(dist.rglob("*"), reverse=True):
            if path.is_file() and path.resolve() not in written:
                path.unlink()
            elif path.is_dir() and not any(path.iterdir()):
                path.rmdir()

        rendered_paths = {page.path for page in pages}
        for route in self.config.nav_routes():
            if route.path not in rendered_paths:
                warnings.append(
                    f"navigation route `{route.path}` was not rendered; its link will 404"
                )

        return BuildReport(base_url=base, files=sorted(files), warnings=warnings)

    def render_sitemap(self, absolute: str, pages: list[Rendered]) -> str:
        """Sitemap of every exported page, using the absolute site address."""
        lines = [
            '<?xml version="1.0" encoding="UTF-8"?>',
            '<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">',
        ]
        for page in sorted(pages, key=lambda page: page.path):
            loc = escape_xml(f"{absolute}{page.path}", quote=False)
            lines.append(f"  <url><loc>{loc}</loc></url>")
        lines.append("</urlset>")
        return "\n".join(lines) + "\n"

    def feed_collection(self) -> Collection | None:
        """First collection marked ``feed = true``, if any."""
        collections, _ = self.collections()
        for collection in collections.values():
            if collection.model.feed and collection.items:
                return collection
        return None

    def render_feed(self, absolute: str, collection: Collection) -> str:
        """Atom feed of the newest entries, with absolute links."""
        items = collection.items[:20]
        updated = feed_timestamp(items[0].text("date")) if items else feed_timestamp(None)
        lines = [
            '<?xml version="1.0" encoding="utf-8"?>',
            '<feed xmlns="http://www.w3.org/2005/Atom">',
            f"  <title>{escape_xml(self.config.title)}</title>",
            f'  <link href="{escape_xml(absolute + "/")}"/>',
            f'  <link rel="self" href="{escape_xml(absolute + "/feed.xml")}"/>',
            f"  <id>{escape_xml(absolute + "/")}</id>",
            f"  <subtitle>{escape_xml(self.config.description)}</subtitle>",
            f"  <updated>{updated}</updated>",
        ]
        for item in items:
            link = f"{absolute}{collection.item_path(item)}"
            lines.extend(
                [
                    "  <entry>",
                    f"    <title>{escape_xml(item.text('title') or titleize(item.slug))}</title>",
                    f'    <link href="{escape_xml(link)}"/>',
                    f"    <id>{escape_xml(link)}</id>",
                    f"    <updated>{feed_timestamp(item.text('date'))}</updated>",
                    f"    <summary>{escape_xml(item.summary())}</summary>",
                    "  </entry>",
                ]
            )
        lines.append("</feed>")
        return "\n".join(lines) + "\n"

    def render_404(self, base_url: str) -> str:
        """Render the 404 page, using ``app/views/pages/404.html`` when it exists."""
        base = normalize_base(base_url)
        lang = self.config.default_language
        renderer = Renderer(self.root / "app" / "views", base, self.strings_for(lang))
        context = {
            "lang": lang,
            "content_lang": self.config.content_language,
            "translated": lang == self.config.content_language,
            "languages": self.languages_json("/404", lang),
            "site": self.site_json(base, lang),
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
        lang, requested = self.split_language(request_path)
        renderer = Renderer(self.root / "app" / "views", base, self.strings_for(lang))
        collections, _ = self.collections(include_drafts=True, lang=lang)
        path = normalize_request(requested)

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
                prefix = self.config.prefix(lang)
                for info in self.list_pages(collection, route, controller, prefix):
                    if normalize_request(info.path) != path:
                        continue
                    if info.template != controller.template and not renderer.has_template(
                        info.template
                    ):
                        continue
                    out = normalize_request(request_path)
                    logical = info.path[len(prefix) :] if prefix else info.path
                    return Rendered(
                        path=out,
                        html=self._render(
                            renderer,
                            route,
                            controller,
                            collection,
                            None,
                            out,
                            logical,
                            lang,
                            page_info=info,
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
                    html=self._render(
                        renderer,
                        route,
                        controller,
                        collection,
                        item,
                        normalize_request(request_path),
                        path,
                        lang,
                    ),
                )

        return None

    def list_pages(
        self,
        collection: Collection | None,
        route: Route,
        controller: Controller,
        prefix: str,
    ) -> list[ListPage]:
        """Every page a list route exports: its chunks and its tag pages."""
        base_path = f"{prefix}{route.path}"
        if collection is None:
            return [ListPage(path=base_path, template=controller.template)]

        model = collection.model
        items = collection.items
        per_page = model.per_page if model.per_page and model.per_page > 0 else 0
        chunks = (
            [items[index : index + per_page] for index in range(0, len(items), per_page)]
            if per_page and len(items) > per_page
            else [items]
        )
        count = len(chunks)
        urls = [
            base_path if number == 1 else f"{base_path}/page/{number}"
            for number in range(1, count + 1)
        ]
        groups = tag_groups(collection) if model.tags else []
        tags = [
            {
                "name": name,
                "slug": slug,
                "url": f"{prefix}{model.tags}/{slug}",
                "count": len(entries),
            }
            for name, slug, entries in groups
        ]

        pages: list[ListPage] = []
        for number, chunk in enumerate(chunks, start=1):
            pages.append(
                ListPage(
                    path=urls[number - 1],
                    items=list(chunk),
                    template=controller.template,
                    page=number,
                    page_count=count,
                    page_urls=list(urls),
                    prev_url=urls[number - 2] if number > 1 else None,
                    next_url=urls[number] if number < count else None,
                )
            )

        if model.tags and groups:
            tag_prefix = f"{prefix}{model.tags}"
            pages.append(
                ListPage(path=tag_prefix, template="pages/tags.html")
            )
            for name, slug, entries in groups:
                pages.append(
                    ListPage(
                        path=f"{tag_prefix}/{slug}",
                        items=list(entries),
                        template="pages/tag.html",
                        tag=name,
                    )
                )
        return pages

    def _render(
        self,
        renderer: Renderer,
        route: Route,
        controller: Controller,
        collection: Collection | None,
        item: Item | None,
        rendered_path: str,
        logical_path: str,
        lang: str,
        page_info: ListPage | None = None,
    ) -> str:
        """Render one page of a route with its own context."""
        return renderer.render(
            page_info.template if page_info else controller.template,
            self.context(
                renderer,
                route,
                controller,
                collection,
                item,
                rendered_path,
                logical_path,
                lang,
                page_info=page_info,
            ),
        )

    # -- context --------------------------------------------------------

    def site_json(self, base: str, lang: str) -> dict:
        return {
            "title": self.config.title,
            "description": self.config.description,
            "lang": lang,
            "content_language": self.config.content_language,
            "base_url": base,
            "url": self.config.url.rstrip("/"),
        }

    def languages_json(self, logical_path: str, current: str) -> list[dict]:
        """One entry per language, linked to the same page in that language."""
        out = []
        for code in self.config.language_list():
            url = f"{self.config.prefix(code)}{logical_path}"
            out.append(
                {
                    "code": code,
                    "label": language_label(code),
                    "url": url,
                    "path": url,
                    "active": code == current,
                }
            )
        return out

    def nav_json(self, base: str, active: str | None, prefix: str = "") -> list[dict]:
        return [
            {
                "title": route.title or titleize(route.controller),
                "path": f"{prefix}{route.path}",
                "path_plain": route.path,
                "url": f"{prefix}{route.path}",
                "active": route.path == active,
            }
            for route in self.config.nav_routes()
        ]

    def item_json(self, item: Item, path: str, lang: str | None = None) -> dict:
        data = dict(item.data)
        data["slug"] = item.slug
        # Site-relative url: templates pass it through `url()`.
        data["url"] = path
        data.setdefault("title", titleize(item.slug))
        data["summary"] = item.summary()
        data["translated"] = lang in item.languages if lang else False
        return data

    def context(
        self,
        renderer: Renderer,
        route: Route,
        controller: Controller,
        collection: Collection | None,
        item: Item | None,
        rendered_path: str,
        logical_path: str,
        lang: str,
        page_info: ListPage | None = None,
    ) -> dict:
        base = renderer.base_url

        title = (item.text("title") if item else None) or route.title or self.config.title

        description = (
            route.description
            or (item.text("summary") if item else None)
            or self.config.description
        )

        selected = (
            page_info.items
            if page_info is not None
            else (collection.items if collection is not None else [])
        )
        items = []
        if collection is not None:
            for entry in selected:
                items.append(self.item_json(entry, collection.item_path(entry), lang))

        prefix = self.config.prefix(lang)
        tags: list[dict] = []
        if collection is not None and collection.model.tags:
            tags = [
                {
                    "name": name,
                    "slug": slug,
                    "url": f"{prefix}{collection.model.tags}/{slug}",
                    "count": len(entries),
                }
                for name, slug, entries in tag_groups(collection)
            ]

        pagination = None
        if page_info is not None:
            pagination = {
                "page": page_info.page,
                "count": page_info.page_count,
                "paths": list(page_info.page_urls),
                "prev": page_info.prev_url,
                "next": page_info.next_url,
            }
        feed_url = f"{prefix}/feed.xml" if self.feed_collection() else ""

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
            "lang": lang,
            "content_lang": self.config.content_language,
            "translated": lang == self.config.content_language
            or (item is not None and lang in item.languages),
            "languages": self.languages_json(logical_path, lang),
            "site": self.site_json(base, lang),
            "page": {
                "title": title,
                "description": description,
                "path": rendered_path,
                "path_plain": logical_path,
                "url": rendered_path,
            },
            "nav": self.nav_json(base, route.path, self.config.prefix(lang)),
            "items": items,
            "item": self.item_json(item, rendered_path, lang) if item else None,
            "collection": collection_json,
            "content_html": content_html,
            "pagination": pagination,
            "tags": tags,
            "tag": page_info.tag if page_info is not None else None,
            "feed_url": feed_url,
        }


def split_entry_language(slug: str, languages: list[str]) -> tuple[str, str]:
    """Split ``hello.en`` into ``("hello", "en")``.

    Only a known language code at the end of the slug counts, so
    ``release-1.2`` keeps its dot.
    """
    head, _, tail = slug.rpartition(".")
    if head and tail in languages:
        return head, tail
    return slug, ""


def entry_slug(path: Path, directory: Path) -> str:
    """Slug of an entry: its path inside the content folder, without ``.md``.

    ``content/posts/notes/hello.md`` becomes ``notes/hello``, so subfolders
    group entries without a second collection.
    """
    return path.relative_to(directory).with_suffix("").as_posix()


# Latin letters with a diacritic or a ligature, folded to ASCII. The Rust port
# keeps the same table in `ascii_fold`, so both ports build the same tag urls.
_FOLD_TO_ASCII = str.maketrans(
    {
        "à": "a", "á": "a", "â": "a", "ã": "a", "ä": "a", "å": "a",
        "ā": "a", "ă": "a", "ą": "a", "æ": "ae",
        "ç": "c", "ć": "c", "č": "c",
        "ď": "d", "đ": "d",
        "è": "e", "é": "e", "ê": "e", "ë": "e", "ē": "e", "ĕ": "e",
        "ė": "e", "ę": "e", "ě": "e",
        "ğ": "g", "ĝ": "g",
        "ì": "i", "í": "i", "î": "i", "ï": "i", "ī": "i", "į": "i",
        "ł": "l",
        "ñ": "n", "ń": "n", "ň": "n",
        "ò": "o", "ó": "o", "ô": "o", "õ": "o", "ö": "o", "ø": "o",
        "ō": "o", "ő": "o", "œ": "oe",
        "ř": "r",
        "ś": "s", "š": "s", "ß": "ss",
        "ť": "t",
        "ù": "u", "ú": "u", "û": "u", "ü": "u", "ū": "u", "ů": "u",
        "ű": "u",
        "ý": "y", "ÿ": "y",
        "ź": "z", "ž": "z", "ż": "z",
    }
)


def ascii_fold(text: str) -> str:
    """Lowercase text with Latin diacritics folded to ASCII: ``Café`` -> ``cafe``."""
    return unicodedata.normalize("NFC", text.lower()).translate(_FOLD_TO_ASCII)


def tag_slug(name: str) -> str:
    """Url-safe form of a tag: lowercase ASCII words joined by hyphens."""
    out: list[str] = []
    for char in ascii_fold(name):
        if char.isascii() and char.isalnum():
            out.append(char)
        elif out and out[-1] != "-":
            out.append("-")
    return "".join(out).strip("-") or "tag"


def tag_groups(collection: "Collection") -> list[tuple[str, str, list[Item]]]:
    """Tags of a collection in first-seen order: ``(name, slug, entries)``."""
    order: list[str] = []
    grouped: dict[str, list[Item]] = {}
    for item in collection.items:
        for tag in item_tags(item):
            if tag not in grouped:
                grouped[tag] = []
                order.append(tag)
            grouped[tag].append(item)

    used: set[str] = set()
    out: list[tuple[str, str, list[Item]]] = []
    for tag in order:
        slug = tag_slug(tag)
        candidate, number = slug, 2
        while candidate in used:
            candidate = f"{slug}-{number}"
            number += 1
        used.add(candidate)
        out.append((tag, candidate, grouped[tag]))
    return out


def feed_timestamp(date: str | None) -> str:
    """Front matter date as an RFC 3339 stamp, or a safe fallback."""
    fallback = "1970-01-01T00:00:00Z"
    if not date:
        return fallback
    value = date.strip()
    if len(value) == 10:
        return f"{value}T00:00:00Z"
    if "T" in value:
        return value if value.endswith("Z") else f"{value}Z"
    return fallback


def flatten_locale(prefix: str, value: object, out: dict[str, str]) -> None:
    """Turn nested TOML into flat ``a.b`` keys."""
    if isinstance(value, dict):
        for key, child in value.items():
            flatten_locale(f"{prefix}.{key}" if prefix else key, child, out)
    else:
        out[prefix] = value if isinstance(value, str) else str(value)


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
