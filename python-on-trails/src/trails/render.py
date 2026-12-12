"""Template environment with the mandatory ``url()`` and ``link_to()`` helpers.

Templates use Jinja syntax:

.. code-block:: html

   <link rel="stylesheet" href="{{ url('/assets/style.css') }}">
   {{ link_to('About', '/about') }}
"""

from __future__ import annotations

from pathlib import Path

from jinja2 import Environment, FileSystemLoader, TemplateError, TemplateNotFound, select_autoescape
from markupsafe import Markup, escape

from . import TrailsError
from .urls import join_url, normalize_base


class Renderer:
    """One environment per render run, bound to one ``base_url``."""

    def __init__(self, views_dir: Path, base_url: str, strings: dict[str, str] | None = None):
        self.base_url = normalize_base(base_url)
        self.strings = strings or {}
        views_dir = Path(views_dir)
        loader = FileSystemLoader(str(views_dir)) if views_dir.is_dir() else None
        self.env = Environment(
            loader=loader,
            autoescape=select_autoescape(("html", "xml")),
            trim_blocks=True,
            lstrip_blocks=True,
            keep_trailing_newline=True,
        )
        self.env.globals["url"] = self._url
        self.env.globals["link_to"] = self._link_to
        self.env.globals["t"] = self._t

    def _url(self, target: str) -> str:
        return join_url(self.base_url, str(target))

    def _link_to(self, label: str, target: str) -> Markup:
        href = escape(join_url(self.base_url, str(target)))
        return Markup(f'<a href="{href}">{escape(label)}</a>')

    def _t(self, key: str) -> Markup:
        """Translation of ``key``. A missing key prints itself."""
        return Markup(escape(self.strings.get(str(key), str(key))))

    def has_template(self, name: str) -> bool:
        try:
            self.env.get_template(name)
            return True
        except TemplateNotFound:
            return False

    def render(self, name: str, context: dict) -> str:
        try:
            template = self.env.get_template(name)
        except TemplateNotFound as error:
            raise TrailsError(f"view `{name}` not found: {error}") from error
        try:
            return template.render(**context)
        except TemplateError as error:
            raise TrailsError(f"cannot render `{name}`: {error}") from error
