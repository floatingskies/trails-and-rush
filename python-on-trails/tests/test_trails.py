"""End-to-end tests: ``trails init``, ``url()`` resolution and ``trails build``."""

from __future__ import annotations

from pathlib import Path

import pytest

from trails import TrailsError, scaffold
from trails.server import relative_path
from trails.site import Site, output_path, tag_slug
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


def _add_posts(root: Path, count: int) -> None:
    for number in range(count):
        (root / f"content/posts/post-{number}.md").write_text(
            "---\n"
            f'title: "Post {number}"\n'
            f'date: "2026-03-0{number + 1}"\n'
            "tags: [rust, web]\n"
            "---\n\n"
            f"Body {number}.\n",
            encoding="utf-8",
        )


def test_pagination_splits_a_list_into_pages(tmp_path: Path) -> None:
    root = new_site(tmp_path, "paged")
    (root / "content/posts/welcome.md").unlink()
    _add_posts(root, 3)
    model = root / "app/models/posts.toml"
    model.write_text(model.read_text() + 'per_page = 2\n', encoding="utf-8")
    index = root / "app/views/pages/posts.html"
    index.write_text(
        "<html><body>page {{ pagination.page }}/{{ pagination.count }} "
        "{% for post in items %}{{ post.title }} {% endfor %}"
        "{% if pagination.next %}<a href=\"{{ url(pagination.next) }}\">next</a>{% endif %}"
        "</body></html>",
        encoding="utf-8",
    )

    report = Site.load(root).build()
    assert "posts/page/2/index.html" in report.files
    first = (root / "dist/posts/index.html").read_text(encoding="utf-8")
    second = (root / "dist/posts/page/2/index.html").read_text(encoding="utf-8")
    assert "page 1/2" in first and "page 2/2" in second
    assert "Post 0" not in first and "Post 0" in second
    assert "/posts/page/2" in first


def test_tag_index_and_tag_pages_are_generated(tmp_path: Path) -> None:
    root = new_site(tmp_path, "tags")
    _add_posts(root, 1)
    model = root / "app/models/posts.toml"
    model.write_text(model.read_text() + 'tags = "/tags"\n', encoding="utf-8")
    (root / "app/views/pages/tags.html").write_text(
        "<html><body>{% for tag in tags %}{{ tag.name }}:{{ tag.count }}{% endfor %}</body></html>",
        encoding="utf-8",
    )
    (root / "app/views/pages/tag.html").write_text(
        "<html><body>{{ tag }}{% for post in items %}{{ post.title }}{% endfor %}</body></html>",
        encoding="utf-8",
    )

    report = Site.load(root).build()
    assert "tags/index.html" in report.files
    assert "tags/rust/index.html" in report.files
    index = (root / "dist/tags/index.html").read_text(encoding="utf-8")
    assert "rust:1" in index and "web:1" in index
    page = (root / "dist/tags/rust/index.html").read_text(encoding="utf-8")
    assert "rust" in page and "Post 0" in page


def test_slugs_follow_folders_and_front_matter(tmp_path: Path) -> None:
    root = new_site(tmp_path, "slugs")
    notes = root / "content/posts/notes"
    notes.mkdir()
    (notes / "hello.md").write_text(
        '---\ntitle: "Hello"\ndate: "2026-04-01"\n---\n\nHi.\n', encoding="utf-8"
    )
    (root / "content/posts/renamed.md").write_text(
        '---\ntitle: "Renamed"\nslug: "custom"\ndate: "2026-04-02"\n---\n\nHi.\n',
        encoding="utf-8",
    )

    Site.load(root).build()
    assert (root / "dist/posts/notes/hello/index.html").is_file()
    assert (root / "dist/posts/custom/index.html").is_file()
    assert not (root / "dist/posts/renamed").exists()


def test_feed_uses_absolute_links(tmp_path: Path) -> None:
    root = new_site(tmp_path, "feed")
    _add_posts(root, 1)
    model = root / "app/models/posts.toml"
    model.write_text(model.read_text() + "feed = true\n", encoding="utf-8")
    routes = root / "config/routes.toml"
    routes.write_text('url = "https://example.com/site"\n' + routes.read_text(), encoding="utf-8")

    report = Site.load(root).build()
    assert "feed.xml" in report.files
    feed = (root / "dist/feed.xml").read_text(encoding="utf-8")
    assert "<feed" in feed
    assert "https://example.com/site/posts/post-0" in feed
    assert "<updated>2026-03-01T00:00:00Z</updated>" in feed


def test_tag_slugs_match_the_rust_port() -> None:
    assert tag_slug("Café") == "cafe"
    assert tag_slug("Ação") == "acao"
    assert tag_slug("São Paulo") == "sao-paulo"
    assert tag_slug("Ström & Übung") == "strom-ubung"
    assert tag_slug("日本語") == "tag"


def test_build_reuses_unchanged_files_and_drops_stale_ones(tmp_path: Path) -> None:
    root = new_site(tmp_path, "incremental")
    Site.load(root).build()
    stale = root / "dist/old-page/index.html"
    stale.parent.mkdir(parents=True)
    stale.write_text("old", encoding="utf-8")
    keep = root / "dist/about/index.html"
    before = keep.stat().st_mtime_ns

    report = Site.load(root).build()
    assert not stale.exists(), "a stale file survived the build"
    assert keep.stat().st_mtime_ns == before, "an unchanged page was rewritten"
    assert "about/index.html" in report.files


def test_entries_render_in_their_own_language(tmp_path: Path) -> None:
    root = new_site(tmp_path, "i18n")
    routes = root / "config/routes.toml"
    routes.write_text(
        'languages = ["en", "pt"]\ndefault_language = "en"\ncontent_language = "en"\n'
        + routes.read_text(encoding="utf-8"),
        encoding="utf-8",
    )
    (root / "content/posts/hello.md").write_text(
        '---\ntitle: "Hello"\ndate: "2026-05-01"\n---\n\nEnglish body.\n', encoding="utf-8"
    )
    (root / "content/posts/hello.pt.md").write_text(
        '---\ntitle: "Olá"\ndate: "2026-05-01"\n---\n\nCorpo em português.\n', encoding="utf-8"
    )
    # No Portuguese file: the base entry must be the fallback even when the
    # translation sorts first on disk.
    (root / "content/posts/plain.md").write_text(
        '---\ntitle: "Plain"\ndate: "2026-05-02"\n---\n\nBase body.\n', encoding="utf-8"
    )
    (root / "content/posts/plain.de.md").write_text(
        '---\ntitle: "Schlicht"\ndate: "2026-05-02"\n---\n\nDeutscher Text.\n', encoding="utf-8"
    )

    report = Site.load(root).build()
    assert report.warnings == []
    en = (root / "dist/posts/hello/index.html").read_text(encoding="utf-8")
    pt = (root / "dist/pt/posts/hello/index.html").read_text(encoding="utf-8")
    assert "English body." in en and "Olá" not in en
    assert "Corpo em português." in pt and "Hello" not in pt
    fallback = (root / "dist/pt/posts/plain/index.html").read_text(encoding="utf-8")
    assert "Base body." in fallback and "Deutscher Text." not in fallback
