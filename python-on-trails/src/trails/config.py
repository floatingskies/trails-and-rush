"""Site configuration: routes, controllers and collection models."""

from __future__ import annotations

import tomllib
from dataclasses import dataclass, field
from pathlib import Path

from . import TrailsError


@dataclass
class Route:
    path: str
    controller: str
    title: str | None = None
    description: str | None = None
    nav: bool = False


@dataclass
class SiteConfig:
    base_url: str = "/"
    title: str = "My Site"
    description: str = ""
    lang: str = "en"
    # Absolute public address of the site root, for example
    # "https://user.github.io/repo". Empty means no sitemap and no robots.txt.
    url: str = ""
    # Languages the site is published in. Empty means one language.
    languages: list[str] = field(default_factory=list)
    # Language served at the site root. Other languages get a prefix.
    default_language: str = "en"
    # Language of the Markdown content (one language, many interfaces).
    content_language: str = "en"
    routes: list[Route] = field(default_factory=list)

    @classmethod
    def load(cls, path: Path) -> "SiteConfig":
        raw = read_toml(path, "config/routes.toml")
        routes = [
            Route(
                path=entry["path"],
                controller=entry["controller"],
                title=entry.get("title"),
                description=entry.get("description"),
                nav=bool(entry.get("nav", False)),
            )
            for entry in raw.get("routes", [])
        ]
        return cls(
            base_url=raw.get("base_url", "/"),
            title=raw.get("title", "My Site"),
            description=raw.get("description", ""),
            lang=raw.get("lang", "en"),
            url=raw.get("url", ""),
            languages=raw.get("languages", []),
            default_language=raw.get("default_language", "en"),
            content_language=raw.get("content_language", "en"),
            routes=routes,
        )

    def nav_routes(self) -> list[Route]:
        return [route for route in self.routes if route.nav]

    def language_list(self) -> list[str]:
        """Languages to render, always including the default one first."""
        return list(dict.fromkeys([self.default_language, *self.languages]))

    def prefix(self, lang: str) -> str:
        """Prefix of a language: empty for the default language."""
        return "" if lang == self.default_language else f"/{lang}"


@dataclass
class Controller:
    """``app/controllers/<name>.toml``"""

    template: str
    collection: str | None = None
    content: str | None = None
    dynamic_only: bool = False


@dataclass
class Model:
    """``app/models/<name>.toml``"""

    source: str | None = None
    route: str | None = None
    sort_by: str = "date"
    order: str = "desc"
    title: str | None = None
    # Entries per page. Zero or unset means one long list.
    per_page: int | None = None
    # Path of the tag pages, for example "/tags". Empty means no tag pages.
    tags: str | None = None
    # Write an Atom feed of this collection at /feed.xml.
    feed: bool = False

    def source_dir(self, name: str) -> str:
        return self.source or f"content/{name}"

    def url_route(self, name: str) -> str:
        return self.route or f"/{name}/:slug"

    @property
    def ascending(self) -> bool:
        return self.order.lower() == "asc"


def read_toml(path: Path, label: str) -> dict:
    """Read one TOML file and turn every failure into one readable message."""
    try:
        return tomllib.loads(path.read_text(encoding="utf-8"))
    except (OSError, tomllib.TOMLDecodeError) as error:
        raise TrailsError(f"{label}: {error}") from error


def load_controllers(directory: Path) -> dict[str, Controller]:
    out: dict[str, Controller] = {}
    if not directory.is_dir():
        return out
    for path in sorted(directory.glob("*.toml")):
        raw = read_toml(path, f"app/controllers/{path.name}")
        if "template" not in raw:
            raise TrailsError(f"app/controllers/{path.name}: missing `template`")
        out[path.stem] = Controller(
            template=raw["template"],
            collection=raw.get("collection"),
            content=raw.get("content"),
            dynamic_only=bool(raw.get("dynamic_only", False)),
        )
    return out


def load_models(directory: Path) -> dict[str, Model]:
    out: dict[str, Model] = {}
    if not directory.is_dir():
        return out
    for path in sorted(directory.glob("*.toml")):
        raw = read_toml(path, f"app/models/{path.name}")
        per_page = raw.get("per_page")
        out[path.stem] = Model(
            source=raw.get("source"),
            route=raw.get("route"),
            sort_by=raw.get("sort_by", "date"),
            order=raw.get("order", "desc"),
            title=raw.get("title"),
            per_page=int(per_page) if per_page else None,
            tags=raw.get("tags"),
            feed=bool(raw.get("feed", False)),
        )
    return out


def language_label(code: str) -> str:
    """Native name of a language code, shown in the language switcher."""
    return {
        "en": "English",
        "pt": "Português",
        "es": "Español",
        "ja": "日本語",
        "zh": "中文",
        "de": "Deutsch",
        "fr": "Français",
        "it": "Italiano",
    }.get(code, code)


def titleize(slug: str) -> str:
    """``contact-us`` / ``contact_us`` -> ``Contact Us``."""
    parts = [part for part in slug.replace("-", " ").replace("_", " ").split() if part]
    return " ".join(part[:1].upper() + part[1:] for part in parts)
