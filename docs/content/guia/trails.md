---
title: "Python on Trails"
ordem: "10"
summary: "The Python port: a small package, editable install, and the same conventions."
---

`trails` is a Python package with a console script. It builds the same tree as
Rush, with the same route table and the same templates.

## Source layout

```
python-on-trails/
├── pyproject.toml
├── src/trails/
│   ├── cli.py         argparse entry point
│   ├── config.py      routes, controllers, models
│   ├── content.py     front matter and Markdown
│   ├── render.py      Jinja2 environment and helpers
│   ├── site.py        render and build
│   ├── server.py      trails serve
│   ├── scaffold.py    init and generators
│   ├── urls.py        base_url resolution
│   └── scaffold/      files written by init
└── tests/test_trails.py
```

## Dependencies

| Package | Use |
| --- | --- |
| `jinja2` | templates |
| `markdown` | Markdown to HTML |
| `pyyaml` | front matter |

The CLI uses `argparse` and the server uses `http.server`, both from the
standard library.

## Install and run

```bash
cd python-on-trails
uv venv && uv pip install -e .
source .venv/bin/activate

trails init my-site
cd my-site
trails serve
trails build --base-url /my-site
```

With pip instead of uv:

```bash
python -m venv .venv
.venv/bin/pip install -e .
```

## Behaviour notes

- Template errors stop the build with the file name.
- Front matter is parsed with `yaml.safe_load` and must be a mapping.
- Entries with `draft: true` are skipped by `build` and shown by `serve`.
- `url` in the config writes `sitemap.xml` and `robots.txt`.
- Parsed collections are cached between preview requests, so a reload does not
  re-read every Markdown file. A changed file is read again.
- The development server is threaded and prints one line per request.
- `build` deletes `dist/` before writing.

## Tests

```bash
cd python-on-trails
uv pip install -e ".[dev]"
.venv/bin/python -m pytest
```

The suite covers the same cases as the Rust one: creation, `url()`, build,
generators, `dynamic_only`, stale files and the server prefix rules.
