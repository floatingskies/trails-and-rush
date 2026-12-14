"""Markdown content with front matter."""

from __future__ import annotations

import re
from dataclasses import dataclass, field
from functools import lru_cache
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
    # Languages that have their own file for this entry.
    languages: set = field(default_factory=set)

    @property
    def is_draft(self) -> bool:
        """``draft: true`` in front matter keeps an entry out of ``build``."""
        return self.data.get("draft") is True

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


def item_tags(item: "Item") -> list[str]:
    """Tags of one entry: a YAML list, or one comma-separated string."""
    value = item.data.get("tags")
    if value is None:
        return []
    if isinstance(value, str):
        parts = [part.strip() for part in value.split(",")]
        return [part for part in parts if part]
    if isinstance(value, (list, tuple)):
        out = []
        for part in value:
            text = str(part).strip()
            if text:
                out.append(text)
        return out
    return []


def markdown_to_html(text: str) -> str:
    return markdown_lib.markdown(text, extensions=["extra", "sane_lists"])


@lru_cache(maxsize=256)
def _read_markdown_cached(path: str, _mtime_ns: int, _size: int) -> str:
    """Parse a file once per version. The stamp is part of the cache key."""
    return markdown_to_html(Path(path).read_text(encoding="utf-8"))


def read_markdown(path: Path) -> str:
    """Markdown file as HTML, re-parsed only when the file changes."""
    stat = path.stat()
    return _read_markdown_cached(str(path), stat.st_mtime_ns, stat.st_size)
