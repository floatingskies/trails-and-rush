"""Markdown content with front matter."""

from __future__ import annotations

import re
from dataclasses import dataclass, field
from pathlib import Path

import markdown as markdown_lib
import yaml

from . import TrailsError

_TAG_RE = re.compile(r"<[^>]+>")


@dataclass
class Item:
    """One entry of a collection."""

    slug: str
    data: dict = field(default_factory=dict)
    html: str = ""

    def text(self, key: str) -> str | None:
        """Front matter value as plain text, whatever its type."""
        value = self.data.get(key)
        if value is None:
            return None
        if isinstance(value, bool):
            return "true" if value else "false"
        if isinstance(value, (str, int, float)):
            return str(value)
        return str(value)

    def summary(self) -> str:
        """``summary`` from front matter, or the first ~160 characters of the body."""
        explicit = self.text("summary")
        if explicit:
            return explicit
        plain = " ".join(_TAG_RE.sub(" ", self.html).split())
        if len(plain) <= 160:
            return plain
        return plain[:160].rstrip() + "…"


def split_front_matter(raw: str) -> tuple[dict, str]:
    """Split ``---`` front matter from the Markdown body."""
    text = raw.lstrip("\ufeff").replace("\r\n", "\n")
    head = text.lstrip("\n")
    if not head.startswith("---"):
        return {}, text
    rest = head[3:]
    if not rest.startswith("\n"):
        return {}, text
    rest = rest[1:]

    lines = rest.splitlines(keepends=True)
    offset = 0
    for line in lines:
        marker = line.rstrip()
        if marker in ("---", "..."):
            block = rest[:offset]
            body = rest[offset + len(line) :]
            if not block.strip():
                return {}, body
            try:
                data = yaml.safe_load(block)
            except yaml.YAMLError as error:
                raise TrailsError(f"invalid front matter: {error}") from error
            if data is None:
                return {}, body
            if not isinstance(data, dict):
                raise TrailsError(
                    "front matter must be a YAML mapping (key: value lines)"
                )
            return data, body
        offset += len(line)

    raise TrailsError("unterminated front matter: add a closing `---` line")


def markdown_to_html(text: str) -> str:
    return markdown_lib.markdown(text, extensions=["extra", "sane_lists"])


def read_markdown(path: Path) -> str:
    return markdown_to_html(path.read_text(encoding="utf-8"))
