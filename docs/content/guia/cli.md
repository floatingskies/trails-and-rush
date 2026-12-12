---
title: "CLI reference"
ordem: "04"
summary: "Every command, every flag, and what the generators create."
---

`rush` and `trails` accept the same commands.

| Command | What it does |
| --- | --- |
| `init <name>` | Creates a site in `./<name>`. |
| `init <name> --force` | Writes into a folder that already has files. |
| `g page <name>` | Controller + view + `[[routes]]` entry. |
| `g collection <name>` | Model + content folder + index and detail views + two controllers + two routes. |
| `g ... --force` | Overwrites generated files. |
| `serve` | Dev server on `127.0.0.1:4000`. |
| `serve -p 8080` | Another port. |
| `serve --base-url /my-repo` | Preview as if published under a subpath. |
| `build` | Writes the static site into `dist/`. |
| `build --base-url /my-repo` | Overrides `base_url` for this build. |

`g` is an alias for `generate`: `trails g page contact` and
`trails generate page contact` are the same command.

`serve` and `build` must run inside a site folder, that is, a folder with
`config/routes.toml`.

## What `g page` writes

```bash
trails g page contact
```

```
app/controllers/contact.toml     # template = "pages/contact.html"
app/views/pages/contact.html     # extends the layout
config/routes.toml               # new [[routes]] block, nav = true
```

The route is added only if the path is not already there.

## What `g collection` writes

```bash
trails g collection notes
```

```
app/models/notes.toml
app/controllers/notes_index.toml
app/controllers/notes_show.toml
app/views/pages/notes.html
app/views/pages/notes_show.html
content/notes/first-notes.md
config/routes.toml               # /notes and /notes/:slug
```

## Names

Names may use letters, digits, `-` and `_`, and must start with a letter. The
name is used as a file name and as a URL segment. Use lowercase.

## Exit codes

| Code | Meaning |
| --- | --- |
| `0` | Success. Build warnings do not change this. |
| `1` | Fatal error: missing config, missing template, broken front matter, invalid name. |

## Warnings

`build` prints warnings to standard error and keeps going:

- route points to a missing controller;
- controller names a missing model;
- route has a parameter but no collection;
- route is marked `dynamic_only`;
- an entry misses a value used in the path;
- two entries produce the same URL;
- a menu route was not rendered.

A warning is not a failure. Check it before you deploy.
