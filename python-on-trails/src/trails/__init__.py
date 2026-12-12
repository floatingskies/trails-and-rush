"""Python on Trails — a web framework and static site generator built on
convention over configuration.

The package mirrors the generated site layer by layer:

* :mod:`trails.config` — ``config/routes.toml``, controllers and models.
* :mod:`trails.content` — Markdown files with front matter.
* :mod:`trails.render` — Jinja templates plus the mandatory ``url()`` helper.
* :mod:`trails.site` — loads a site, renders routes and exports ``dist/``.
* :mod:`trails.server` — the development server used by ``trails serve``.
* :mod:`trails.scaffold` — ``init``, ``generate page``, ``generate collection``.
* :mod:`trails.urls` — ``base_url`` aware link resolution.
"""

__version__ = "0.1.0"


class TrailsError(Exception):
    """One readable message for everything that can fail in a user project."""
