# Rust on Rush

A small web framework and static site generator written in Rust, built on
convention over configuration. `rush init` writes a complete project; `rush
serve` previews it; `rush build` exports plain HTML, CSS and JS into `dist/`,
ready for GitHub Pages and GitLab Pages.

## Install

```bash
cd rust-on-rush
cargo install --path .        # installs the `rush` binary
# or run without installing:
cargo run -- build
```

Requirements: Rust 1.75 or newer.

## Quick start

```bash
rush init my-site
cd my-site
rush serve                    # http://127.0.0.1:4000
rush build                    # static site in dist/
rush build --base-url /my-site
```

## CLI

| Command | What it does |
| --- | --- |
| `rush init <name> [--force]` | Creates the full project: layout, pages, a `posts` collection, assets and the two CI files. |
| `rush generate page <name>` (alias `rush g page`) | Creates `app/controllers/<name>.toml`, `app/views/pages/<name>.html` and a `[[routes]]` entry. |
| `rush generate collection <name>` (alias `rush g collection`) | Creates the model, `content/<name>/` with a sample entry, index + show views, two controllers and two routes. |
| `rush serve [--port 4000] [--base-url /subpath]` | Development server. Renders on every request, with live reload in the browser. Preview and build share one code path. |
| `rush build [--base-url /subpath]` | Writes `dist/`: pretty URLs, `404.html`, `.nojekyll`, and a copy of `public/`. |

## Collections at scale

`app/models/<name>.toml` takes three extra fields:

| Field | What it does |
| --- | --- |
| `per_page` | Splits the list route into `/posts`, `/posts/page/2`, and so on. Templates get `pagination`. |
| `tags` | Writes `/tags` and `/tags/<tag>` from `app/views/pages/tags.html` and `tag.html`. |
| `feed` | Writes `dist/feed.xml` (Atom). Needs `url` in `config/routes.toml`. |

`rush build` writes only files whose bytes changed, and deletes files it no
longer produces. Slugs follow the path inside the content folder; a `slug:` key
in the front matter wins.

## Project layout written by `init`

```
my-site/
├── config/routes.toml           # base_url, title, [[routes]]
├── app/
│   ├── controllers/*.toml       # one file per route: template + data
│   ├── models/*.toml            # collection definitions
│   └── views/
│       ├── layouts/application.html
│       ├── partials/{nav,footer}.html
│       └── pages/{home,about,posts,posts_show,404}.html
├── content/
│   ├── posts/*.md               # collection entries (front matter + Markdown)
│   └── pages/about.md
├── public/assets/{style.css,app.js}
├── dist/                        # build output
├── .github/workflows/deploy.yml
└── .gitlab-ci.yml
```

### Routes and controllers

`config/routes.toml` maps a path to a controller:

```toml
[[routes]]
path = "/about"
controller = "about"
title = "About"
nav = true
```

`app/controllers/about.toml` says what to render:

```toml
template = "pages/about.html"     # relative to app/views/
content = "content/pages/about.md" # optional, rendered into content_html
```

A controller can also load a collection:

```toml
template = "pages/posts.html"
collection = "posts"     # provides `items`
```

`app/models/posts.toml` defines where entries live and what their URL looks
like:

```toml
source = "content/posts"
route = "/posts/:slug"
sort_by = "date"
order = "desc"
```

Entries are Markdown files with YAML front matter. The file name becomes the
`:slug`, so `content/posts/hello.md` is published at `/posts/hello`.

### Template context

| Variable | Contents |
| --- | --- |
| `site.title`, `site.description`, `site.lang`, `site.base_url`, `site.url` | from `config/routes.toml` |
| `page.title`, `page.description`, `page.path`, `page.url` | current page |
| `nav` | list of `{title, path, url, active}` for `nav = true` routes |
| `items` | entries of the controller collection |
| `item` | current entry, on routes with parameters |
| `content_html` | Markdown of the controller `content` file, or of the current entry, as HTML; print with `\| safe` |
| `collection` | `{name, title, count}` when a collection is loaded |

Helpers:

```html
<link rel="stylesheet" href="{{ url('/assets/style.css') }}">
<a href="{{ url('/about') }}">About</a>
{{ link_to('About', '/about') }}
```

`url()` prefixes `base_url`. It leaves `https://`, `mailto:` and `#anchor`
targets untouched.

## The two static-hosting problems

### base_url and subpaths

Local preview runs at `/`. Project pages run at `/<repo>/`. Templates only ever
call `url()`, so no link, stylesheet or image breaks in either place. Override
the base without editing files:

```bash
rush build --base-url /meu-repo
```

`rush serve --base-url /meu-repo` shows the same thing: `/` redirects to
`/meu-repo/`, and plain paths such as `/about` still work. The prefix only
matches whole segments (`/demolition` is not inside `/demo`).

### Dev/static parity

`rush serve` and `rush build` use the same renderer. Every collection route is
pre-rendered with clean URLs:

```
dist/index.html
dist/about/index.html
dist/posts/index.html
dist/posts/hello/index.html    # /posts/hello works without .html
dist/404.html                  # served by GitHub Pages and GitLab Pages
dist/.nojekyll                 # keeps GitHub Pages from running Jekyll
```

A controller marked `dynamic_only = true` cannot be exported. `rush build` says
so and skips it, instead of publishing a broken link.

## Sitemap, drafts and safety

Set the absolute address of the published site:

```toml
# config/routes.toml
url = "https://user.github.io/my-site"
```

`rush build` then writes `dist/sitemap.xml` (every page, every language) and
`dist/robots.txt`. Without `url`, neither file is written.

An entry with `draft: true` in its front matter is skipped by `build` with a
warning, and still shown by `rush serve`. Delete the line to publish.

The development server listens on `127.0.0.1` only and sends
`X-Content-Type-Options: nosniff`, `Referrer-Policy: no-referrer`,
`X-Frame-Options: SAMEORIGIN` and `Cache-Control: no-store`. It is not a public
server.

## Deploy

### GitHub Pages

```bash
git init && git add . && git commit -m "initial site"
git remote add origin git@github.com:you/my-site.git
git push -u origin main
```

Then **Settings → Pages → Source: GitHub Actions**. `.github/workflows/deploy.yml`
reads `${{ github.event.repository.name }}`, uses `--base-url /<repo>` unless
the repository is `<owner>.github.io`, uploads `dist/` with
`actions/upload-pages-artifact` and publishes with `actions/deploy-pages`.

### GitLab Pages

Push to GitLab. `.gitlab-ci.yml` builds with `--base-url /$CI_PROJECT_NAME`
(or `/` for `*.gitlab.io` pages), moves `dist/` to `public/` and exposes
`artifacts: paths: [public]`.

Both pipelines install the CLI with `cargo install rust-on-rush`. To install
from a repository instead, set the `RUSH_GIT` variable, for example
`RUSH_GIT=https://github.com/you/rust-on-rush`.

The install is cached between runs (`~/.rush-tools` on GitHub, `.tools/` on
GitLab), so only the first pipeline pays for it. Bump `CACHE_VERSION` in the
workflow to force a fresh install.

## Development

```bash
cargo build
cargo test
cargo clippy --all-targets
```

The test suite covers project creation, `url()` resolution for `/` and
`/subpath`, and a full build of `dist/`.

## License

MIT
