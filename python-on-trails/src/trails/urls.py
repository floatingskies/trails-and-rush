"""``base_url`` aware link resolution.

A site can live at ``/`` (local preview, user pages) or at ``/my-repo``
(project pages on GitHub Pages and GitLab Pages). Templates never build links
by hand: they call ``url("/about")`` and this module prefixes the base.
"""

EXTERNAL_PREFIXES = (
    "http://",
    "https://",
    "//",
    "mailto:",
    "tel:",
    "data:",
    "javascript:",
    "#",
)


def is_external(target: str) -> bool:
    """Targets that must never be touched by ``base_url``."""
    return target.startswith(EXTERNAL_PREFIXES)


def normalize_base(base: str) -> str:
    """Leading slash, no trailing slash, never empty."""
    base = (base or "").strip()
    if not base:
        return "/"
    if not base.startswith("/"):
        base = "/" + base
    while len(base) > 1 and base.endswith("/"):
        base = base[:-1]
    return base


def join_url(base: str, target: str) -> str:
    """Join a site-relative path with the base url.

    >>> join_url("/", "/assets/style.css")
    '/assets/style.css'
    >>> join_url("/meu-repo", "/assets/style.css")
    '/meu-repo/assets/style.css'
    >>> join_url("/meu-repo/", "about")
    '/meu-repo/about'
    >>> join_url("/meu-repo", "/")
    '/meu-repo/'
    >>> join_url("/meu-repo", "https://example.com")
    'https://example.com'
    """
    if is_external(target):
        return target
    base = normalize_base(base)
    target = (target or "").strip()
    if not target:
        return base

    cut = len(target)
    for index, char in enumerate(target):
        if char in "#?":
            cut = index
            break
    path, suffix = target[:cut], target[cut:]

    if not path.startswith("/"):
        path = "/" + path

    out = path if base == "/" else base + path
    while "//" in out:
        out = out.replace("//", "/")
    return out + suffix
