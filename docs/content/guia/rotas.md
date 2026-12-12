---
title: "Routes and clean URLs"
ordem: "06"
summary: "Static routes, parameter routes, output files, 404, and the subpath problem."
---

## Static routes

A route without parameters renders once:

```toml
[[routes]]
path = "/about"
controller = "about"
```

The controller names the template:

```toml
template = "pages/about.html"
```

## Routes with parameters

A route with `:params` renders once per entry of the controller collection:

```toml
[[routes]]
path = "/posts/:slug"
controller = "posts_show"
```

`app/models/posts.toml` gives the folder and the entry URL:

```toml
source = "content/posts"
route = "/posts/:slug"
```

The file name of the Markdown file fills `:slug`. Any front matter key works as
a parameter:

```toml
path = "/talks/:year/:slug"
```

Entries missing a value are skipped, with a warning.

## Output files

| Route | File |
| --- | --- |
| `/` | `dist/index.html` |
| `/about` | `dist/about/index.html` |
| `/posts/hello` | `dist/posts/hello/index.html` |

Folders with `index.html` give clean URLs. `/posts/hello` works without `.html`
on GitHub Pages and GitLab Pages.

## The 404 page

`build` always writes `dist/404.html`. It uses
`app/views/pages/404.html` when the file exists. Both hosts serve it for unknown
paths.

## `dynamic_only`

A route that depends on request data cannot become a file. Mark the controller:

```toml
template = "pages/search.html"
collection = "posts"
dynamic_only = true
```

`build` skips it and prints a warning. `serve` still renders it.

## The subpath problem

Project pages live under a subpath:

| Where | URL | `base_url` |
| --- | --- | --- |
| Local preview | `127.0.0.1:4000/` | `/` |
| GitHub project pages | `user.github.io/repo/` | `/repo` |
| GitLab project pages | `user.gitlab.io/repo/` | `/repo` |
| User pages or custom domain | `user.github.io/` | `/` |

Templates never write a raw path:

```html
<link rel="stylesheet" href="{{ url('/assets/style.css') }}">
```

`url()` adds the base. Set it in `config/routes.toml` or per build:

```bash
trails build --base-url /repo
```

The value is normalized: a leading slash is added, trailing slashes removed.

## Preview a subpath

```bash
trails serve --base-url /repo
```

- `/` redirects to `/repo/`.
- `/repo/about` renders `/about`.
- `/about` also renders, for old links.
- The prefix matches whole segments only: `/repo-old` is not `/repo`.
