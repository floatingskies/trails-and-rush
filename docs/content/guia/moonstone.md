---
title: "Lua on Moonstone"
ordem: "11"
summary: "The Lua port: no package dependencies, the same conventions and a small engine you can read."
---

`moonstone` is a Lua script with no Lua package dependencies. It writes the
same project tree as the other two ports, reads the same route table and builds
the same clean URLs.

## Source layout

```
lua-on-moonstone/
├── bin/moonstone          the command
├── src/moonstone/
│   ├── cli.lua            commands and flags
│   ├── site.lua           render and build
│   ├── scaffold.lua       init and generators
│   ├── server.lua         moonstone serve
│   ├── template.lua       Jinja-like templates and helpers
│   ├── toml.lua           small TOML reader
│   ├── frontmatter.lua    YAML front matter
│   ├── markdown.lua       Markdown to HTML
│   └── urls.lua           base_url resolution
├── scaffold/              files written by init
└── tests/run.lua
```

## Dependencies

None beyond Lua 5.4 (5.3 also works). The template engine, the TOML reader,
the front matter reader and the Markdown renderer are part of the repository.
The preview uses `python3 -m http.server` to serve `dist/`.

## Install and run

```bash
cd lua-on-moonstone
lua bin/moonstone init my-site
cd my-site
lua ../bin/moonstone serve
lua ../bin/moonstone build --base-url /my-site
```

Or install the command:

```bash
sudo make install
moonstone --version
```

## Behaviour notes

- Templates support `{{ value }}`, `{% if %}`, `{% for %}`, `{% block %}`,
  `{% extends %}`, `{% include %}` and the `safe` filter. The engine is small
  on purpose.
- Front matter is a flat YAML mapping: strings, numbers, booleans and one-line
  arrays.
- Entries with `draft: true` are skipped by `build` and shown by `serve`.
- `url` in the config writes `sitemap.xml`, `robots.txt` and `feed.xml`.
- `build` replaces `dist/`, so no file from an older build stays behind.
- `serve` builds the site and serves it with `python3 -m http.server`. It does
  not render on every request or reload the browser.

## Tests

```bash
cd lua-on-moonstone
lua tests/run.lua
```

The suite covers links with and without a subpath, TOML, front matter,
templates, project creation, a full build, drafts, feeds, sitemaps, tag slugs
and both generators.
