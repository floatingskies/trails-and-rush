# Trails & Rush

Two static site frameworks that share one set of conventions:

| Framework | Language | Command | Folder |
| --- | --- | --- | --- |
| **Rust on Rush** | Rust 1.75+ | `rush` | [`rust-on-rush/`](rust-on-rush/README.md) |
| **Python on Trails** | Python 3.10+ | `trails` | [`python-on-trails/`](python-on-trails/README.md) |

They are independent: different code, different install. They only share an
idea: a website is a folder of conventions, not a pile of configuration.

You write Markdown and HTML. The framework turns that into a static site in
`dist/`, ready for GitHub Pages and GitLab Pages.

```
config/routes.toml     routes, title, base_url
app/controllers/       one file per route: which view, which data
app/models/            collection definitions
app/views/             layout, partials, pages
content/               Markdown entries with front matter
public/                assets copied as-is into the build
dist/                  build output
```

## Why two frameworks?

To show the same design in two languages, and to let you pick your tool:

- Choose **Rust on Rush** for a single binary, fast builds and no runtime.
- Choose **Python on Trails** for a short dependency list and easy edits.

Both follow the same rules. A project made with one is easy to read for
someone who knows the other.

## Live sites

Both sites are built with these frameworks and deployed by the included
pipelines:

- **Documentation**: <https://floatingskies.github.io/trails-and-rush/> — this
guide, built with Rust on Rush. Source: [`docs/`](docs/README.md).
- **Float on Trails**: <https://floatingskies.github.io/float-on-trails/> — a
personal blog with long posts and a catalogue of 36 projects, built with Python
on Trails. Source:
<https://github.com/floatingskies/float-on-trails>.

---

## Languages

Both frameworks publish a site in several languages, with no extra dependency:

```toml
languages = ["en", "pt", "es", "ja", "zh", "de"]
default_language = "en"
content_language = "en"
```

- The default language keeps the plain paths. The others live under `/<code>/`.
- `config/locales/<code>.toml` holds the interface strings. Templates call
  `{{ t('nav.guide') }}`. A missing key falls back to the default language, then
  to the key itself.
- The context has `lang`, `translated` and `languages` (code, label, url,
  active) for the language switcher and the `hreflang` links.
- Content stays in `content_language`. A page in another language shows the same
  text, with a notice. Translate the Markdown file or the `content` file to
  change it.

The documentation site is published in the six languages above.

## Sitemap, drafts and safety

`build` can write two files for search engines. They need the absolute address
of the site:

```toml
# config/routes.toml
url = "https://user.github.io/my-site"
```

- `dist/sitemap.xml` lists every exported page, in every language.
- `dist/robots.txt` points at the sitemap.
- Templates get `site.url` for canonical links.
- Without `url`, neither file is written. The build never invents an address.

An entry can stay private while you write it:

```markdown
---
title: "Not ready"
draft: true
---
```

- `build` skips the entry and prints a warning with the count.
- `serve` renders it, so you can preview it.
- Delete the line to publish.

A draft is not a secret. The file is still in the repository.

The preview server answers on `127.0.0.1` only. It sends
`X-Content-Type-Options: nosniff`, `Referrer-Policy: no-referrer`,
`X-Frame-Options: SAMEORIGIN` and `Cache-Control: no-store`. It is a
development tool, not a public server.

## Requirements

**Rust on Rush**

- Rust 1.75 or newer (`rustup` recommended).
- No other system dependency.

**Python on Trails**

- Python 3.10 or newer.
- `pip` and a virtual environment, or `uv`.

Both need `git` only for deployment.

---

## Install

**Rust on Rush**

```bash
cd rust-on-rush
cargo install --path .      # installs the `rush` binary into ~/.cargo/bin
rush --version
```

Run it without installing:

```bash
cd rust-on-rush
cargo run -- build
```

**Python on Trails**

```bash
cd python-on-trails

# with uv
uv venv
uv pip install -e .

# or with pip
python -m venv .venv
.venv/bin/pip install -e .

.venv/bin/trails --version
```

Activate the environment (`source .venv/bin/activate`) so that `trails` is on
your `PATH`.

---

## Quick start

### Rust on Rush

```bash
rush init my-site
cd my-site
rush serve                  # http://127.0.0.1:4000
rush build                  # static site in dist/
```

### Python on Trails

```bash
trails init my-site
cd my-site
trails serve                # http://127.0.0.1:4000
trails build                # static site in dist/
```

`init` writes a working site: home page, about page, a `posts` collection with
two entries, a navigation bar, CSS, JS, and the two CI files. Nothing else is
needed to deploy.

---

## Build a website, step by step

The example uses `trails`. Every step works the same with `rush`.

### 1. Create the project

```bash
trails init portfolio
cd portfolio
```

Look at the tree:

```
portfolio/
├── config/routes.toml
├── app/
│   ├── controllers/{home,about,posts_index,posts_show}.toml
│   ├── models/posts.toml
│   └── views/
│       ├── layouts/application.html
│       ├── partials/{nav,footer}.html
│       └── pages/{home,about,posts,posts_show,404}.html
├── content/
│   ├── posts/{welcome,base-url-and-you}.md
│   └── pages/about.md
├── public/assets/{style.css,app.js}
├── dist/
├── .github/workflows/deploy.yml
└── .gitlab-ci.yml
```

### 2. Start the preview

```bash
trails serve
```

Open `http://127.0.0.1:4000`. The server renders on every request: edit a file,
reload the page, see the change. There is no live reload in the browser; you
press reload yourself.

### 3. Set the site name and language

Edit `config/routes.toml`:

```toml
base_url = "/"
title = "Ana's Portfolio"
description = "Work, notes and experiments."
lang = "pt-BR"
```

`title` appears in the header, the footer and the `<title>` tag. `lang` goes on
the `<html>` tag.

### 4. Edit the home page

`app/views/pages/home.html` extends the layout and fills one block:

```html
{% extends "layouts/application.html" %}

{% block content %}
  <section class="hero">
    <h1>{{ site.title }}</h1>
    <p class="lead">{{ site.description }}</p>
    <p><a class="button" href="{{ url('/about') }}">About me</a></p>
  </section>
{% endblock %}
```

Rules for templates:

- `{% extends %}` must be the first line.
- Put page content inside `{% block content %}`.
- Override `{% block title %}` if you want another browser title.
- Use `{{ url('/path') }}` for every internal link. Never write `href="/path"`
  by hand, or the site breaks when it is published under a subpath.

### 5. Add a page

With the generator:

```bash
trails g page contact
```

This creates three things:

1. `app/controllers/contact.toml` — the route's controller.
2. `app/views/pages/contact.html` — the view, already linked to the layout.
3. A `[[routes]]` entry in `config/routes.toml`.

```
Generated page `/contact`:
  app/controllers/contact.toml
  app/views/pages/contact.html
  config/routes.toml
```

The route is added with `nav = true`, so it appears in the menu.

Or do it by hand. Add to `config/routes.toml`:

```toml
[[routes]]
path = "/contact"
controller = "contact"
title = "Contact"
nav = true
```

Add `app/controllers/contact.toml`:

```toml
template = "pages/contact.html"
```

Add `app/views/pages/contact.html` with your HTML.

The controller is the difference from a plain template engine: it decides what
data the view receives.

### 6. Add a collection

A collection is a folder of Markdown files with a shared layout. A blog is a
collection. So is a list of projects, recipes or talks.

```bash
trails g collection projects
```

It creates:

```
app/models/projects.toml           # where entries live, what url they get
app/controllers/projects_index.toml # the list page
app/controllers/projects_show.toml  # one entry
app/views/pages/projects.html       # list view
app/views/pages/projects_show.html  # detail view
content/projects/first-projects.md  # sample entry
config/routes.toml                  # /projects and /projects/:slug
```

Write an entry, `content/projects/lantern.md`:

```markdown
---
title: "Lantern"
date: "2026-03-01"
summary: "A lamp that follows the sun."
tags: [hardware, light]
---

The body is Markdown. Headings, lists, code and images work.

## Parts

- LED panel
- servo
```

The file name becomes the URL slug: `/projects/lantern`.

Use the front matter in the view. In `app/views/pages/projects_show.html`:

```html
<h1>{{ item.title }}</h1>
<p class="meta">{{ item.date }} — {{ item.summary }}</p>
<div class="prose">{{ content_html | safe }}</div>
```

### 7. Add an image or a stylesheet

Put files in `public/`. They are copied to the root of `dist/`:

```
public/images/lantern.jpg   ->  dist/images/lantern.jpg
public/assets/style.css     ->  dist/assets/style.css
```

Use them with the same helper:

```html
<img src="{{ url('/images/lantern.jpg') }}" alt="Lantern">
<link rel="stylesheet" href="{{ url('/assets/style.css') }}">
```

### 8. Build and check

```bash
trails build --base-url /portfolio
```

Output:

```
Built 10 HTML pages into dist/ (base_url = /portfolio)
  dist/404.html
  dist/about/index.html
  dist/contact/index.html
  dist/index.html
  dist/projects/first-projects/index.html
  dist/projects/index.html
  ...
```

Inspect the result before you deploy:

```bash
# serve the parent folder so the subpath works like on Pages
cd .. && python3 -m http.server 8000
# open http://127.0.0.1:8000/portfolio/
```

A plain file server redirects `/portfolio/about` to `/portfolio/about/`, which
is what GitHub Pages and GitLab Pages do too.

### 9. Deploy

Push the folder to GitHub or GitLab. The CI files are already there. See
[GitHub Pages](#deploy-to-github-pages) and
[GitLab Pages](#deploy-to-gitlab-pages).

---

## CLI reference

Both CLIs accept the same commands.

| Command | What it does |
| --- | --- |
| `init <name>` | Creates a new site in `./<name>`. |
| `init <name> --force` | Writes into a folder that already has files. |
| `generate page <name>` / `g page <name>` | Controller + view + route. |
| `generate collection <name>` / `g collection <name>` | Model + content folder + list and detail views + two controllers + two routes. |
| `generate ... --force` | Overwrites generated files. |
| `serve` | Dev server on `127.0.0.1:4000`. |
| `serve -p 8080` | Another port. |
| `serve --base-url /my-repo` | Preview as if published under a subpath. |
| `build` | Writes the static site into `dist/`. |
| `build --base-url /my-repo` | Overrides `base_url` for this build only. |

`build` and `serve` must run inside a site folder (a folder with
`config/routes.toml`).

### Exit codes

- `0` — success. Build warnings do not fail the build.
- `1` — a fatal error: missing config, missing template, broken front matter,
  invalid name.

Warnings are printed to standard error and never stop the build.

---

## Project anatomy

### `config/routes.toml`

The only configuration file. It holds site data and the route table.

```toml
base_url = "/"
title = "My Site"
description = "A static site built with convention over configuration."
lang = "en"

[[routes]]
path = "/"
controller = "home"
title = "Home"
nav = true
```

| Key | Default | Meaning |
| --- | --- | --- |
| `base_url` | `"/"` | Path where the site is published. See [base_url](#base_url-and-subpaths). |
| `title` | `"My Site"` | Site name, used by templates and the 404 page. |
| `description` | `""` | Default meta description. |
| `lang` | `"en"` | Value of `<html lang>`. |
| `url` | `""` | Absolute address of the site root. When set, `build` writes `sitemap.xml` and `robots.txt`. |
| `[[routes]]` | — | One block per route. |

Route fields:

| Field | Required | Meaning |
| --- | --- | --- |
| `path` | yes | URL path. May contain `:params`, for example `/posts/:slug`. |
| `controller` | yes | File name in `app/controllers/`, without `.toml`. |
| `title` | no | Menu label and default page title. |
| `description` | no | Page meta description; overrides the site description. |
| `nav` | no (`false`) | Adds the route to the navigation bar. |

### `app/controllers/<name>.toml`

A controller answers two questions: which view, and which data.

```toml
template = "pages/about.html"        # required, relative to app/views/
collection = "posts"                 # optional, loads app/models/posts.toml
content = "content/pages/about.md"   # optional, Markdown rendered into content_html
dynamic_only = false                 # optional, see below
```

| Field | Default | Meaning |
| --- | --- | --- |
| `template` | — (required) | View path inside `app/views/`. |
| `collection` | none | Model name. Fills `items`; on a route with params, also `item`. |
| `content` | none | Markdown file, relative to the site root. Its HTML goes into `content_html`. |
| `dynamic_only` | `false` | Marks a route that cannot be exported statically. |

If a controller has `content`, that HTML wins over the entry body. Without
`content`, a detail route uses the body of the current entry.

### `app/models/<name>.toml`

A model describes a collection. It does not list entries; a folder does.

```toml
source = "content/posts"
route = "/posts/:slug"
sort_by = "date"
order = "desc"
title = "Posts"
```

| Field | Default | Meaning |
| --- | --- | --- |
| `source` | `content/<name>` | Folder with the Markdown entries. |
| `route` | `/<name>/:slug` | URL pattern for one entry. |
| `sort_by` | `"date"` | Front matter field used for sorting. |
| `order` | `"desc"` | `asc` or `desc`. |
| `title` | `"<Name>"` | Human name, available as `collection.title`. |

### `content/<collection>/*.md`

Markdown with YAML front matter:

```markdown
---
title: "Hello"
date: "2026-01-15"
tags: [rust, web]
summary: "Optional. Defaults to the first 160 characters."
---

Body in Markdown.
```

- The file name is the slug. `content/posts/hello-world.md` becomes
  `/posts/hello-world`.
- Any front matter key is available in templates.
- `slug` and `url` are added by the framework. `summary` is filled when absent.
- `draft: true` keeps an entry out of `build`; `serve` still shows it.
- Entries are read from subfolders too, but the slug is always the file name,
  so keep names unique.

---

## Templates

Both frameworks use Jinja syntax. Rust on Rush uses minijinja; Python on Trails
uses Jinja2. The scaffold only uses tags that both support.

### Layout and blocks

`app/views/layouts/application.html` holds the frame. Pages fill blocks:

```html
{% extends "layouts/application.html" %}

{% block title %}Contact · {{ site.title }}{% endblock %}

{% block content %}
  <h1>{{ page.title }}</h1>
{% endblock %}
```

The scaffold layout defines two blocks: `title` and `content`.

### Partials

Files in `app/views/partials/` are included by path:

```html
{% include "partials/footer.html" %}
```

Partials see the same context as the page.

### Context reference

| Variable | Type | Contents |
| --- | --- | --- |
| `site.title` | string | From `config/routes.toml`. |
| `site.description` | string | From `config/routes.toml`. |
| `site.lang` | string | Language for `<html lang>`. |
| `site.base_url` | string | Normalized base, `/` or `/my-repo`. |
| `site.url` | string | Absolute site address from `url`, or empty. |
| `page.title` | string | Route title, entry title, or site title. |
| `page.description` | string | Route description, entry summary, or site description. |
| `page.path` | string | The route path, for example `/about`. |
| `page.url` | string | Same as `page.path`; pass it through `url()`. |
| `nav` | list | `{title, path, url, active}` for routes with `nav = true`; pass `url` through `url()`. |
| `items` | list | Entries of the controller collection, sorted. |
| `item` | object or null | Current entry on routes with params; `null` elsewhere. |
| `content_html` | string | Markdown as HTML. Print with `\| safe`. |
| `collection` | object or null | `{name, title, count}` when a collection is loaded. |

An entry in `items` and `item` has all front matter keys plus:

| Field | Contents |
| --- | --- |
| `slug` | File name without `.md`. |
| `url` | Site-relative URL, for example `/posts/hello`. Pass through `url()`. |
| `summary` | Front matter `summary`, or the start of the body. |

### Helpers

| Helper | Example | Result with `base_url = "/repo"` |
| --- | --- | --- |
| `url(target)` | `{{ url('/about') }}` | `/repo/about` |
| `link_to(label, target)` | `{{ link_to('About', '/about') }}` | `<a href="/repo/about">About</a>` |

`url()` rules:

- Adds the `base_url` in front of the path.
- Adds a missing leading slash.
- Leaves `https://`, `mailto:`, `tel:`, `#anchor` and `//host` untouched.
- Keeps query strings and anchors: `/about#team` becomes `/repo/about#team`.
- Collapses double slashes.

Use `url()` in `href`, `src`, `action` and `content` attributes. It returns text
that is safe inside an HTML attribute.

### Escaping

HTML files are autoescaped. A front matter value with `<` is printed as text.
Markdown is already HTML, so print it with the `safe` filter:

```html
{{ content_html | safe }}
```

Without `safe`, the reader sees escaped tags.

---

## Routing, URLs and the 404 page

### Static routes

`path = "/about"` renders one page. `app/controllers/about.toml` names the view.

### Routes with parameters

`path = "/posts/:slug"` renders one page per entry of the controller's
collection. `:slug` is filled with the entry slug. Any front matter field works
as a parameter:

```toml
# config/routes.toml
[[routes]]
path = "/talks/:year/:slug"
controller = "talks_show"
```

```toml
# app/models/talks.toml
source = "content/talks"
route = "/talks/:year/:slug"
```

Each entry needs `year` in its front matter and a unique `slug`.

The build skips entries that lack a value and prints a warning.

### Output files

Routes become folders with an `index.html`, so URLs work without `.html`:

| Route | File |
| --- | --- |
| `/` | `dist/index.html` |
| `/about` | `dist/about/index.html` |
| `/posts/hello` | `dist/posts/hello/index.html` |

`dist/404.html` is always generated. GitHub Pages and GitLab Pages serve it for
unknown paths, at any depth.

### What the build writes

```
dist/
├── .nojekyll            # stops GitHub Pages from running Jekyll
├── 404.html
├── index.html
├── about/index.html
├── posts/index.html
├── posts/hello/index.html
└── assets/               # copied from public/
```

`build` deletes `dist/` first. A page you removed from the project cannot
survive in the output.

### `dynamic_only`

Some routes cannot exist as files: a search page, a page that reads the query
string, a preview of user input. Mark the controller:

```toml
template = "pages/search.html"
collection = "posts"
dynamic_only = true
```

- `build` skips the route and prints a warning that the static host will answer
  with `404.html`.
- `serve` still renders it, so development works.

Static hosting has no server-side code. If a page needs a request, it needs a
real backend, and this is not one.

---

## base_url and subpaths

A site can live at two different URLs:

| Where | URL | `base_url` |
| --- | --- | --- |
| Local preview | `http://127.0.0.1:4000/` | `/` |
| GitHub project pages | `https://user.github.io/repo/` | `/repo` |
| GitLab project pages | `https://user.gitlab.io/repo/` | `/repo` |
| User/group pages or custom domain | `https://user.github.io/` | `/` |

`url()` applies the prefix, so one template works in all cases:

```html
<link rel="stylesheet" href="{{ url('/assets/style.css') }}">
```

If `base_url = "/repo"`, that line becomes `/repo/assets/style.css`. If it is
`/`, the line stays `/assets/style.css`.

Set it in `config/routes.toml` or per build:

```bash
rush build --base-url /my-repo
trails build --base-url /my-repo
```

The value is normalized: a leading slash is added and trailing slashes are
removed. `build` uses the flag when given, the config file otherwise.

### Preview a subpath

```bash
trails serve --base-url /my-repo
```

- `/` redirects to `/my-repo/`.
- `/my-repo/about` renders `/about`.
- `/about` also renders, so old local links keep working.
- The prefix must match a whole segment: `/my-repo-old` is not treated as
  inside `/my-repo`.

---

## Deploy to GitHub Pages

### 1. Create the repository

```bash
cd my-site
git init
git add .
git commit -m "initial site"
git remote add origin git@github.com:<you>/my-site.git
git push -u origin main
```

The workflow triggers on pushes to `main`. If your default branch has another
name, edit `branches:` in `.github/workflows/deploy.yml`.

### 2. Allow Pages

In the repository: **Settings → Pages → Build and deployment → Source:
GitHub Actions**.

### 3. Push

Every push to `main` builds and publishes the site at
`https://<you>.github.io/<repo>/`.

### What the workflow does

`.github/workflows/deploy.yml`:

1. Checks out the repository.
2. Restores the cached CLI (`~/.rush-tools` or the pip cache).
3. Installs the CLI if it is not cached yet.
4. Works out `base_url`:
   - repository `<owner>.github.io` → `/`
   - any other repository → `/<repo-name>`
   It reads `${{ github.event.repository.name }}`, so you do not edit the file
   per repository.
5. Runs `build --base-url "$BASE"`.
6. Uploads `dist/` with `actions/upload-pages-artifact`.
7. Publishes with `actions/deploy-pages`.

The workflow needs these permissions, already in the file:

```yaml
permissions:
  contents: read
  pages: write
  id-token: write
```

### Private repositories

GitHub Pages needs a paid plan for private repositories. Public repositories
work for free. The build still runs for private repositories; only the
publishing step needs the plan.

### Custom domain

A custom domain points at the root, so the base is `/`:

```toml
# config/routes.toml
base_url = "/"
```

Add the domain in **Settings → Pages → Custom domain** and put a `CNAME` file
in `public/` with the domain name. It is copied into `dist/` and survives each
build.

---

## Deploy to GitLab Pages

### 1. Push the project

```bash
cd my-site
git init
git add .
git commit -m "initial site"
git remote add origin git@gitlab.com:<you>/my-site.git
git push -u origin main
```

### 2. Run the pipeline

`.gitlab-ci.yml` runs one job named `pages` on the default branch. It:

1. Installs the CLI from the cache, or installs it with `cargo install` /
   `pip install`.
2. Works out `base_url`:
   - project named `<namespace>.gitlab.io` → `/`
   - any other project → `/<project-name>`
3. Runs `build --base-url "$BASE"`.
4. Moves `dist/` to `public/`, because GitLab Pages requires that folder name.
5. Publishes `public/` with `artifacts: paths: [public]`.

### 3. Find the site

**Deploy → Pages** shows the URL: `https://<namespace>.gitlab.io/<project>/`.

If the project is private, GitLab Pages access control follows the project
visibility; enable Pages in **Settings → Pages** if the menu entry is missing.

### Custom domain

Add the domain in **Settings → Pages → New domain**. Set `base_url = "/"` in
`config/routes.toml`. No `CNAME` file is needed for GitLab, but one does no
harm.

---

## CI reference

Both scaffolds ship the same two files with the same knobs.

| Variable | Framework | Meaning |
| --- | --- | --- |
| `RUSH_GIT` | Rust | Empty → `cargo install rust-on-rush`. Set → `cargo install --git <url> --path rust-on-rush`. |
| `TRAILS_GIT` | Python | Empty → `pip install python-on-trails`. Set → `pip install git+<url>`. |
| `CACHE_VERSION` | both | Change it to force a fresh CLI install when the cache is stale. |

Set `RUSH_GIT` or `TRAILS_GIT` while the CLI is not published:

```yaml
env:
  RUSH_GIT: https://github.com/you/rust-on-rush
```

CI caches:

| Host | Rust | Python |
| --- | --- | --- |
| GitHub | `~/.rush-tools` | `~/.cache/pip` |
| GitLab | `.tools/`, `.cargo/` | `.pip-cache/` |

### If the CLI is private

`cargo install --git` and `pip install git+https://...` need read access.

- GitHub Actions: add a token secret and use
  `https://x-access-token:${{ secrets.CLI_TOKEN }}@github.com/you/repo`.
- GitLab: add a CI variable with a deploy token and put it in the URL the same
  way. Mark it masked.

Never put a token in the workflow file.

---

## Warnings and troubleshooting

Warnings go to standard error and the build continues.

| Warning or error | Cause | Fix |
| --- | --- | --- |
| `no config/routes.toml` | Command ran outside a site. | `cd` into the site, or run `init`. |
| `route ... points to the missing controller` | Route names a controller file that does not exist. | Create `app/controllers/<name>.toml` or fix `controller`. |
| `controller ... uses the missing model` | `collection` names a model file that does not exist. | Create `app/models/<name>.toml`. |
| `route ... has parameters but controller ... has no collection` | A `:slug` route with no data source. | Add `collection = "..."` or set `dynamic_only = true`. |
| `... is marked dynamic_only ... NOT exported` | Expected: the route needs a server. | Nothing, unless the page should be static. |
| `skipped ...: entry ... has no <param> value` | Front matter misses a field used in the path. | Add the field or rename the parameter. |
| `duplicate output path` | Two entries produce the same URL. | Rename one file or make the field unique. |
| `view ... not found` | `template` names a missing file. | Check the path inside `app/views/`. |
| `unterminated front matter` | A `.md` file opens `---` and never closes it. | Add the closing `---`. |
| `navigation route ... was not rendered` | A `nav = true` route failed. | Fix the warning above it, or remove the route. |
| Styles and links break on Pages only | `base_url` wrong. | Set `/repo`, or pass `--base-url /repo`. |
| The site shows a directory listing | `dist/` was not built or wrongly served. | Run `build`; put `dist/` at the web root. |

Common fixes:

- **`rush: command not found`** — run `cargo install --path rust-on-rush` or use
  `cargo run --`.
- **`trails: command not found`** — activate the virtual environment:
  `source python-on-trails/.venv/bin/activate`.
- **Port 4000 busy** — `serve -p 8080`.
- **Old page still online after deletion** — CI did not run. Push again; the
  build deletes `dist/` before writing.

---

## Develop the frameworks

**Rust on Rush**

```bash
cd rust-on-rush
cargo test
cargo clippy --all-targets
cargo fmt --check
```

**Python on Trails**

```bash
cd python-on-trails
uv pip install -e ".[dev]"
.venv/bin/python -m pytest
```

Both suites cover: project creation, `url()` with `/` and `/subpath`, a full
`dist/` build with clean URLs and `404.html`, the two generators, `dynamic_only`
warnings, and a rebuild that removes stale files.

---

## Known limits

These frameworks are small on purpose.

- No live reload. `serve` re-renders each request; reload the browser yourself.
- No pagination, tags pages, sitemap or RSS. Add them in a view or a controller
  of your own.
- Slugs come from file names, not from folder paths.
- `build` rewrites `dist/` completely. No incremental builds.
- One site per folder.
- Static hosting only: no forms that submit, no sessions, no database.
- `serve` is for development. It is single-purpose and not hardened for the
  public internet.

## License

MIT.
