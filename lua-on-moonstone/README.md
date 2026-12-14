# Lua on Moonstone

A static site generator and small web framework written in Lua, built on
convention over configuration. `moonstone init` writes a complete project;
`moonstone build` exports plain HTML, CSS and JS into `dist/`, ready for
GitHub Pages and GitLab Pages. It is the third member of the Trails & Rush
family, next to [Rust on Rush](https://github.com/floatingskies/rust-on-rush) and
[Python on Trails](https://github.com/floatingskies/python-on-trails), with the same conventions
and the same output.

```
lua-on-moonstone/
├── bin/moonstone              executable CLI (Lua shebang)
├── src/moonstone/
│   ├── cli.lua                commands and flags
│   ├── config via site.lua    routes, controllers and models
│   ├── content via site.lua   front matter and Markdown
│   ├── template.lua           Jinja-like templates and the url() helper
│   ├── site.lua               render and build
│   ├── server.lua             moonstone serve
│   ├── scaffold.lua           init and generators
│   ├── toml.lua               small TOML reader
│   ├── frontmatter.lua        YAML front matter
│   ├── markdown.lua           Markdown to HTML
│   └── urls.lua               base_url resolution
├── scaffold/                  files written by init
└── tests/run.lua              test suite
```

## Install

Moonstone needs Lua 5.4 or newer (5.3 also works). It has no Lua package
dependencies.

```bash
git clone https://github.com/floatingskies/lua-on-moonstone
cd lua-on-moonstone
sudo install -m755 bin/moonstone /usr/local/bin/moonstone
sudo mkdir -p /usr/local/lib/lua-on-moonstone
sudo cp -r src scaffold /usr/local/lib/lua-on-moonstone/
```

Then point the CLI at the source, or use it from the clone:

```bash
lua bin/moonstone --version
```

On Arch: `sudo pacman -S lua`. On Debian/Ubuntu: `sudo apt install lua5.4`.

## Quick start

```bash
lua bin/moonstone init my-site
cd my-site
lua ../bin/moonstone serve     # http://127.0.0.1:4000
lua ../bin/moonstone build     # static site in dist/
lua ../bin/moonstone build --base-url /my-site
```

If `moonstone` is in your `PATH`, drop the `lua .../bin/` prefix.

## CLI

| Command | What it does |
| --- | --- |
| `moonstone init <name> [--force]` | Creates the full project: layout, pages, a `posts` collection, assets and the two CI files. |
| `moonstone generate page <name>` (alias `moonstone g page`) | Creates `app/controllers/<name>.toml`, `app/views/pages/<name>.html` and a `[[routes]]` entry. |
| `moonstone generate collection <name>` (alias `moonstone g collection`) | Creates the model, `content/<name>/` with a sample entry, index + show views, two controllers and two routes. |
| `moonstone serve [--port 4000] [--base-url /subpath]` | Builds the site and serves `dist/`. Uses `python3 -m http.server`; any static server works. |
| `moonstone build [--base-url /subpath]` | Writes `dist/`: pretty URLs, `404.html`, `.nojekyll`, `public/`, plus a sitemap, `robots.txt` and `feed.xml` when configured. |

`build` replaces `dist/` on every run, so a file it no longer produces does not
stay behind.

## What it shares with the other ports

- The same folder layout: `config/routes.toml`, `app/controllers`,
  `app/models`, `app/views`, `content`, `public`.
- The same route table and the same clean URLs:
  `/posts/hello` becomes `dist/posts/hello/index.html`.
- The same `url()` helper. It prefixes `base_url` and leaves `https://`,
  `mailto:` and `#anchor` alone.
- The same template context: `site`, `page`, `nav`, `items`, `item`,
  `collection`, `content_html`, `languages`, `pagination`, `tags`.
- The same Jinja-style tags: `{{ value }}`, `{% if %}`, `{% for %}`,
  `{% block %}`, `{% extends %}` and `{% include %}`.
- Six interface languages, language-suffixed entries (`hello.en.md`),
  pagination, tag pages, Atom feeds, a sitemap, drafts and `dynamic_only`.

## What is different

- The template engine is small and lives in this repository. It implements the
  tags the scaffold and the guide use. Complex Jinja expressions are not
  supported.
- The Markdown renderer covers headings, paragraphs, lists, quotes, fenced
  code, links, images, bold, italic and inline code.
- The TOML reader covers the TOML a site uses: strings, numbers, booleans,
  arrays, `[tables]` and `[[array tables]]`. Multiline strings are not read.
- `serve` builds `dist/` and serves it with `python3 -m http.server` (or tells
  you the command to run). It does not render on every request or reload the
  browser.
- `build` replaces `dist/` instead of writing only changed files.

## Tests

```bash
lua tests/run.lua
```

The suite covers links with and without a subpath, TOML, front matter,
templates, project creation, a full build, drafts, feeds, sitemaps, tag slugs
and both generators.

## License

MIT.
