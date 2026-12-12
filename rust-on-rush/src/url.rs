//! `base_url` aware link resolution.
//!
//! A site can live at `/` (local preview, user pages) or at `/my-repo`
//! (project pages on GitHub Pages and GitLab Pages). Templates never build
//! links by hand: they call `url("/about")` and this module prefixes the
//! configured base.

/// Targets that must never be touched by `base_url`.
const EXTERNAL_PREFIXES: [&str; 8] = [
    "http://",
    "https://",
    "//",
    "mailto:",
    "tel:",
    "data:",
    "javascript:",
    "#",
];

pub fn is_external(target: &str) -> bool {
    EXTERNAL_PREFIXES
        .iter()
        .any(|prefix| target.starts_with(prefix))
}

/// Normalize a configured base: leading slash, no trailing slash, never empty.
pub fn normalize_base(base: &str) -> String {
    let mut base = base.trim().to_string();
    if base.is_empty() {
        return "/".to_string();
    }
    if !base.starts_with('/') {
        base.insert(0, '/');
    }
    while base.len() > 1 && base.ends_with('/') {
        base.pop();
    }
    base
}

/// Join a site-relative path with the base url.
///
/// ```
/// use rush::join_url;
/// assert_eq!(join_url("/", "/assets/style.css"), "/assets/style.css");
/// assert_eq!(join_url("/meu-repo", "/assets/style.css"), "/meu-repo/assets/style.css");
/// assert_eq!(join_url("/meu-repo/", "about"), "/meu-repo/about");
/// assert_eq!(join_url("/meu-repo", "/"), "/meu-repo/");
/// assert_eq!(join_url("/meu-repo", "https://example.com"), "https://example.com");
/// ```
pub fn join_url(base: &str, target: &str) -> String {
    if is_external(target) {
        return target.to_string();
    }
    let base = normalize_base(base);
    let target = target.trim();
    if target.is_empty() {
        return base;
    }
    let split_at = target.find(['#', '?']).unwrap_or(target.len());
    let (path, suffix) = target.split_at(split_at);
    let mut path = path.to_string();
    if !path.starts_with('/') {
        path.insert(0, '/');
    }
    let mut out = if base == "/" {
        path
    } else {
        format!("{base}{path}")
    };
    while out.contains("//") {
        out = out.replace("//", "/");
    }
    out.push_str(suffix);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn root_base_keeps_paths() {
        assert_eq!(join_url("/", "/about"), "/about");
        assert_eq!(join_url("/", "/"), "/");
        assert_eq!(join_url("/", ""), "/");
        assert_eq!(join_url("/", "/posts/welcome/"), "/posts/welcome/");
    }

    #[test]
    fn subpath_base_is_prefixed_once() {
        assert_eq!(join_url("/meu-repo", "/about"), "/meu-repo/about");
        assert_eq!(join_url("/meu-repo/", "about"), "/meu-repo/about");
        assert_eq!(join_url("meu-repo", "/"), "/meu-repo/");
        assert_eq!(join_url("/meu-repo/", "/"), "/meu-repo/");
    }

    #[test]
    fn anchors_queries_and_external_links_are_kept() {
        assert_eq!(join_url("/repo", "/about#team"), "/repo/about#team");
        assert_eq!(join_url("/repo", "#top"), "#top");
        assert_eq!(
            join_url("/repo", "https://example.com"),
            "https://example.com"
        );
        assert_eq!(
            join_url("/repo", "mailto:hi@example.com"),
            "mailto:hi@example.com"
        );
    }

    #[test]
    fn no_double_slashes() {
        assert_eq!(join_url("//repo//", "/about//x"), "/repo/about/x");
    }
}
