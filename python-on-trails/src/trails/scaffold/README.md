# __SITE_TITLE__

A static site built with Python on Trails, a generator driven by convention
over configuration.

## Layout

```
config/routes.toml          routes, title and base_url
app/controllers/*.toml      one file per route: view + data
app/models/*.toml           collection definitions
app/views/layouts/          shared layout
app/views/partials/         reusable pieces (nav, footer)
app/views/pages/            page templates
content/posts/*.md          collection entries (Markdown + front matter)
public/                     assets copied as-is into dist/
dist/                       build output (generated)
.github/workflows/deploy.yml
.gitlab-ci.yml
```

## Commands

```bash
trails serve                           # preview at http://127.0.0.1:4000
trails serve --base-url /__SITE_NAME__ # preview as if published under a subpath
trails build                           # static site into dist/
trails build --base-url /__SITE_NAME__ # override base_url for deploy
trails g page contact                  # controller + view + route
trails g collection notes              # model + content dir + index/show views + routes
```

## Write an entry

Add `content/posts/my-post.md`:

```markdown
---
title: "My post"
date: "2026-02-01"
tags: [notes]
---

Text.
```

`trails build` writes `dist/posts/my-post/index.html`.

## Deploy

### GitHub Pages

1. Push the repository to GitHub.
2. Open **Settings → Pages** and set the source to **GitHub Actions**.
3. Push to `main`. The workflow detects the repository name, builds with
   `--base-url /<repo>` unless the repository is `<owner>.github.io`, and
   publishes `dist/`.

### GitLab Pages

1. Push the repository to GitLab.
2. The included `.gitlab-ci.yml` builds the site, moves `dist/` to `public/`
   and exposes it as an artifact. GitLab Pages serves it.
3. `--base-url` is set from `$CI_PROJECT_NAME`, except for `*.gitlab.io`
   group/user pages, which stay at `/`.

To install the CLI from source in CI, set `TRAILS_GIT` in the pipeline
variables (for example `https://github.com/you/python-on-trails`). Otherwise CI
runs `pip install python-on-trails`.
