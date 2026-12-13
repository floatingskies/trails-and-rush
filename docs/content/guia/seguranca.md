---
title: "Sitemap, drafts and safety"
ordem: "11"
summary: "A correct public address, private drafts, escaping rules and safe defaults in the preview server."
---

A static site has no login, no database and no secrets in the page. Still, four
things deserve attention: the public address, work in progress, escaping, and
the preview server.

## The public address: `url`

`base_url` is a path. `url` is the whole address of the published site:

```toml
# config/routes.toml
base_url = "/my-site"
url = "https://user.github.io/my-site"
```

With `url` set, `build` writes two more files:

```
dist/sitemap.xml     every page, in every language
dist/robots.txt      a pointer to the sitemap
```

Without `url`, the build writes neither file. It never invents an address.

Templates get `site.url` too. Use it for absolute links:

```html
<link rel="canonical" href="{{ site.url }}{{ page.path }}">
```

`site.url` is empty when the config has no `url`, so guard the tag.

## Drafts

An entry with `draft: true` stays out of the static output:

```markdown
---
title: "Half written"
date: "2026-04-01"
draft: true
---

Text in progress.
```

- `build` skips the entry and prints a warning with the count.
- `serve` still renders it, so you can read it in the browser.
- Delete the line to publish. No other change is needed.

Drafts are a writing tool, not a lock. The file is in the repository and the
repository may be public. Do not put secrets in a draft.

## Escaping

HTML templates are autoescaped. A front matter value with `<` prints as text.

| Where | What happens |
| --- | --- |
| `{{ item.title }}` | Escaped. |
| `{{ content_html \| safe }}` | Not escaped: Markdown is already HTML. |
| `link_to('About', '/about')` | Escapes the label and the href. |
| `url('/about')` | Returns text that is safe inside an attribute. |

Rules:

- Use `safe` only on HTML the build created, such as `content_html`.
- Never pass request data or user input to `safe`.
- Never build an `href` by hand. Use `url()`.

## Paths stay inside the site

`build` refuses a route that leaves `dist/`:

```toml
path = "/../etc"     # error: it must stay inside the site
```

The preview server serves files from `public/` only, and only when the resolved
path is inside that folder. A request for `../../.ssh/id_rsa` gets a 404.

## The preview server

`serve` answers on `127.0.0.1` and sends these headers on every response:

| Header | Value | Reason |
| --- | --- | --- |
| `X-Content-Type-Options` | `nosniff` | The browser keeps the declared type. |
| `Referrer-Policy` | `no-referrer` | Links do not leak the preview address. |
| `X-Frame-Options` | `SAMEORIGIN` | Another site cannot frame the page. |
| `Cache-Control` | `no-store` | An edit is visible on the next reload. |

`serve` is a development tool. It has no authentication, no TLS and no rate
limit. Do not expose it to the internet. To share a preview, build and upload
`dist/` to a static host.

## Secrets in CI

Deploy tokens belong in the CI secret store, never in a file of the site:

- GitHub Actions: a repository secret, read with `${{ secrets.NAME }}`.
- GitLab: a masked CI/CD variable.
- The workflows written by `init` need no token. They use the built-in
  permissions of the host.

A token in `config/routes.toml` is copied into `dist/` by `build`. Treat every
file in the site as public.
