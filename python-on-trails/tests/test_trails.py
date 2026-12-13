"""End-to-end tests: ``trails init``, ``url()`` resolution and ``trails build``."""

from __future__ import annotations

from pathlib import Path

import pytest

from trails import TrailsError, scaffold
from trails.server import relative_path
from trails.site import Site, output_path
from trails.urls import join_url


def new_site(tmp_path: Path, name: str = "demo") -> Path:
    scaffold.init(tmp_path, name)
    return tmp_path / name


def test_init_creates_the_full_convention_layout(tmp_path: Path) -> None:
    root = new_site(tmp_path, "demo-site")

    for path in [
        "config/routes.toml",
        "app/controllers/home.toml",
        "app/controllers/posts_show.toml",
        "app/models/posts.toml",
        "app/views/layouts/application.html",
        "app/views/partials/nav.html",
        "app/views/pages/home.html",
        "app/views/pages/about.html",
        "app/views/pages/posts.html",
        "app/views/pages/posts_show.html",
        "content/posts/welcome.md",
        "public/assets/style.css",
        "dist",
        ".github/workflows/deploy.yml",
        ".gitlab-ci.yml",
        ".gitignore",
        "README.md",
    ]:
        assert (root / path).exists(), f"init did not create `{path}`"

    routes = (root / "config/routes.toml").read_text()
    assert 'title = "Demo Site"' in routes
    assert 'base_url = "/"' in routes
    assert 'path = "/posts/:slug"' in routes

    # Refuses to write into a non-empty directory without force.
    with pytest.raises(TrailsError):
        scaffold.init(tmp_path, "demo-site")
    # force writes again without error.
    scaffold.init(tmp_path, "demo-site", force=True)


def test_url_helper_resolves_root_and_subpath(tmp_path: Path) -> None:
    assert join_url("/", "/assets/style.css") == "/assets/style.css"
    assert join_url("/meu-repo", "/assets/style.css") == "/meu-repo/assets/style.css"
    assert join_url("/meu-repo", "/about") == "/meu-repo/about"
    assert join_url("/meu-repo/", "/") == "/meu-repo/"
    assert join_url("/meu-repo", "/posts/welcome") == "/meu-repo/posts/welcome"
    assert join_url("/meu-repo", "https://example.com") == "https://example.com"
    assert join_url("/meu-repo", "#top") == "#top"

    # The same helper is wired into templates.
    root = new_site(tmp_path, "urls")
    Site.load(root).build("/meu-repo")
    home = (root / "dist/index.html").read_text()
    assert 'href="/meu-repo/assets/style.css"' in home
    assert 'href="/meu-repo/about"' in home
    assert 'href="/meu-repo/posts/welcome"' in home
    assert 'href="/assets/style.css"' not in home


def test_build_exports_clean_urls_assets_and_404(tmp_path: Path) -> None:
    root = new_site(tmp_path)
    report = Site.load(root).build()
    assert report.warnings == []
    assert report.base_url == "/"

    for path in [
        "dist/index.html",
        "dist/about/index.html",
        "dist/posts/index.html",
        "dist/posts/welcome/index.html",
        "dist/posts/base-url-and-you/index.html",
        "dist/404.html",
        "dist/.nojekyll",
        "dist/assets/style.css",
        "dist/assets/app.js",
    ]:
        assert (root / path).is_file(), f"build did not write `{path}`"

    home = (root / "dist/index.html").read_text()
    assert "<title>Home · Demo</title>" in home
    assert 'href="/posts/welcome"' in home

    post = (root / "dist/posts/welcome/index.html").read_text()
    assert "<h1>Welcome to Demo</h1>" in post
    assert "The file name becomes the url" in post
    assert "<h2>What you get</h2>" in post, "markdown is not rendered"

    not_found = (root / "dist/404.html").read_text()
    assert "Page not found" in not_found


def test_build_replaces_dist_and_drops_removed_content(tmp_path: Path) -> None:
    root = new_site(tmp_path)
    site = Site(root)
    site.build()

    # Remove an entry and leave an old file behind, then build again.
    (root / "content/posts/base-url-and-you.md").unlink()
    (root / "dist/stale.html").write_text("old")
    site.build()

    assert not (root / "dist/stale.html").exists(), "stale file survived"
    assert not (root / "dist/posts/base-url-and-you").exists(), "removed entry survived"
    assert (root / "dist/posts/welcome/index.html").is_file()


def test_serve_prefix_matches_whole_segments() -> None:
    assert relative_path("/demo", "/demo/about") == "/about"
    assert relative_path("/demo", "/demo") == "/"
    assert relative_path("/demo", "/demo/") == "/"
    assert relative_path("/demo", "/demolition") == "/demolition"
    assert relative_path("/demo", "/about") == "/about"
    assert relative_path("/", "/about") == "/about"


def test_generate_page_creates_controller_view_and_route(tmp_path: Path) -> None:
    root = new_site(tmp_path, "site")
    files = scaffold.generate_page(root, "contact")
    assert "app/controllers/contact.toml" in files
    assert (root / "app/controllers/contact.toml").is_file()
    assert (root / "app/views/pages/contact.html").is_file()

    routes = (root / "config/routes.toml").read_text()
    assert 'path = "/contact"' in routes
    assert 'controller = "contact"' in routes
    assert 'title = "Contact"' in routes

    with pytest.raises(TrailsError):
        scaffold.generate_page(root, "contact")

    Site.load(root).build()
    assert (root / "dist/contact/index.html").is_file()
    assert "<h1>Contact</h1>" in (root / "dist/contact/index.html").read_text()


def test_generate_collection_creates_model_content_and_routes(tmp_path: Path) -> None:
    root = new_site(tmp_path, "site")
    scaffold.generate_collection(root, "notes")

    for path in [
        "app/models/notes.toml",
        "app/controllers/notes_index.toml",
        "app/controllers/notes_show.toml",
        "app/views/pages/notes.html",
        "app/views/pages/notes_show.html",
        "content/notes/first-notes.md",
    ]:
        assert (root / path).is_file(), f"missing `{path}`"

    report = Site.load(root).build()
    assert report.warnings == []
    assert (root / "dist/notes/index.html").is_file()
    assert (root / "dist/notes/first-notes/index.html").is_file()
    assert 'href="/notes/first-notes"' in (root / "dist/notes/index.html").read_text()


def test_dynamic_only_routes_warn_and_are_not_exported(tmp_path: Path) -> None:
    root = new_site(tmp_path, "site")
    (root / "app/controllers/search.toml").write_text(
        'template = "pages/posts.html"\ncollection = "posts"\ndynamic_only = true\n'
    )
    scaffold.append_route(root, "/search", "search", "Search")

    report = Site.load(root).build()
    assert not (root / "dist/search/index.html").exists()
    assert any("dynamic_only" in warning for warning in report.warnings)


def test_parameter_route_without_collection_is_reported(tmp_path: Path) -> None:
    root = new_site(tmp_path, "site")
    (root / "app/controllers/broken.toml").write_text(
        'template = "pages/about.html"\ncontent = "content/pages/about.md"\n'
    )
    scaffold.append_route(root, "/broken/:slug", "broken", "Broken")

    report = Site.load(root).build()
    assert any("cannot be exported statically" in warning for warning in report.warnings)


def test_draft_entries_are_skipped_by_build_but_previewed(tmp_path: Path) -> None:
    root = new_site(tmp_path, "drafts")
    (root / "content/posts/secret.md").write_text(
        '---\ntitle: "Secret"\ndate: "2026-02-01"\ndraft: true\n---\n\nNot yet.\n',
        encoding="utf-8",
    )

    report = Site.load(root).build()
    assert not (root / "dist/posts/secret").exists(), "a draft was exported"
    assert any("draft" in warning for warning in report.warnings)

    page = Site.load(root).render_page("/posts/secret", "/")
    assert page is not None and "Not yet." in page.html


def test_url_config_writes_sitemap_and_robots(tmp_path: Path) -> None:
    root = new_site(tmp_path, "seo")
    routes = root / "config/routes.toml"
    routes.write_text(
        'url = "https://example.com/site/"\n' + routes.read_text(encoding="utf-8"),
        encoding="utf-8",
    )

    report = Site.load(root).build()
    assert "sitemap.xml" in report.files
    assert "robots.txt" in report.files

    sitemap = (root / "dist/sitemap.xml").read_text(encoding="utf-8")
    assert "<loc>https://example.com/site/</loc>" in sitemap
    assert "https://example.com/site/posts/welcome</loc>" in sitemap

    robots = (root / "dist/robots.txt").read_text(encoding="utf-8")
    assert "Sitemap: https://example.com/site/sitemap.xml" in robots


def test_output_paths_are_clean_urls() -> None:
    assert output_path("/") == Path("index.html")
    assert output_path("/about") == Path("about/index.html")
    assert output_path("/posts/my-post/") == Path("posts/my-post/index.html")
    with pytest.raises(TrailsError):
        output_path("/../etc")


def test_languages_render_prefixed_pages_with_translations(tmp_path: Path) -> None:
    root = new_site(tmp_path, "site")
    locales = root / "config/locales"
    locales.mkdir()
    (locales / "en.toml").write_text('greet = "Hello"\n', encoding="utf-8")
    (locales / "pt.toml").write_text('greet = "Olá"\n', encoding="utf-8")
    routes = root / "config/routes.toml"
    routes.write_text(
        'languages = ["en", "pt"]\ndefault_language = "en"\n' + routes.read_text(),
        encoding="utf-8",
    )
    (root / "app/views/pages/home.html").write_text(
        '<html lang="{{ lang }}">{{ t("greet") }}</html>', encoding="utf-8"
    )

    report = Site.load(root).build()
    assert "pt/index.html" in report.files
    pt = (root / "dist/pt/index.html").read_text(encoding="utf-8")
    assert "Olá" in pt and 'lang="pt"' in pt
    assert "Hello" in (root / "dist/index.html").read_text(encoding="utf-8")
