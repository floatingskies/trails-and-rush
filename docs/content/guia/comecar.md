---
title: "Start a site"
ordem: "02"
summary: "Create a project, preview it, change a page, and build the static output."
---

One command writes a working site: a home page, an about page, a `posts`
collection with two entries, a layout, a navigation bar, CSS, JS and the two CI
files.

## Create the project

```bash
trails init my-site
cd my-site
```

With Rush, use `rush` instead:

```bash
rush init my-site
cd my-site
```

`init` refuses to write into a folder that already has files. Add `--force` to
write anyway.

## Preview

```bash
trails serve
```

Open `http://127.0.0.1:4000`. The server renders on every request: edit a file
and the tab reloads itself. The reload script exists only in `serve`; `build`
never writes it to `dist/`.

To simulate a project page under a subpath:

```bash
trails serve --base-url /my-site
```

## Change something

| I want to change | File |
| --- | --- |
| Site name, language, `base_url` | `config/routes.toml` |
| Home page | `app/views/pages/home.html` |
| Shared frame | `app/views/layouts/application.html` |
| Menu | `config/routes.toml` (`nav = true`) |
| Colors and spacing | `public/assets/style.css` |
| A post | `content/posts/*.md` |

## Build

```bash
trails build
```

The output goes to `dist/`:

```
dist/index.html
dist/about/index.html
dist/posts/welcome/index.html
dist/posts/index.html
dist/404.html
dist/assets/style.css
```

`build` deletes `dist/` first. A page removed from the project cannot survive in
the output.

To publish under a subpath:

```bash
trails build --base-url /my-site
```

## Check the output

Serve the folder with any static server:

```bash
cd dist && python3 -m http.server 8000
```

Open `http://127.0.0.1:8000/`. For a subpath build, serve the parent folder and
open the subpath instead.

## Next

Add a page with `trails g page contact`. Add a collection with
`trails g collection notes`. Both are covered in the
[CLI reference](/guia/cli).
