---
title: "Configuration reference"
ordem: "08"
summary: "Every field of routes.toml, controllers, models and entries."
---

## `config/routes.toml`

| Key | Default | Meaning |
| --- | --- | --- |
| `base_url` | `"/"` | Path where the site is published. |
| `title` | `"My Site"` | Site name. |
| `description` | `""` | Default meta description. |
| `lang` | `"en"` | Value of `<html lang>`. |
| `url` | `""` | Absolute address of the site root. When set, `build` writes `sitemap.xml` and `robots.txt`. |
| `[[routes]]` | — | One block per route. |

Route fields:

| Field | Required | Meaning |
| --- | --- | --- |
| `path` | yes | URL path. May contain `:params`. |
| `controller` | yes | File in `app/controllers/`, without `.toml`. |
| `title` | no | Menu label and default page title. |
| `description` | no | Page meta description. |
| `nav` | no (`false`) | Adds the route to the menu. |

## Controller

`app/controllers/<name>.toml`

| Field | Default | Meaning |
| --- | --- | --- |
| `template` | — (required) | View path inside `app/views/`. |
| `collection` | none | Model name. Fills `items` and, on parameter routes, `item`. |
| `content` | none | Markdown file, relative to the site root, rendered into `content_html`. |
| `dynamic_only` | `false` | Route cannot be exported statically. |

If `content` is set, it wins over the entry body.

## Model

`app/models/<name>.toml`

| Field | Default | Meaning |
| --- | --- | --- |
| `source` | `content/<name>` | Folder with the entries. |
| `route` | `/<name>/:slug` | URL of one entry. |
| `sort_by` | `"date"` | Front matter field used to sort. |
| `order` | `"desc"` | `asc` or `desc`. |
| `title` | `"<Name>"` | Human name, available as `collection.title`. |

## Entry front matter

```markdown
---
title: "Hello"
date: "2026-01-15"
tags: [rust, web]
summary: "Optional. Defaults to the first 160 characters."
---
```

- `slug` is the file name.
- `url` is the entry path; pass it through `url()`.
- `summary` is filled when absent.
- `draft: true` keeps the entry out of `build`; `serve` still shows it.
- Any other key is available in templates.

## Files the build writes

| File | Always |
| --- | --- |
| `dist/index.html` | if route `/` exists |
| `dist/<path>/index.html` | per route |
| `dist/404.html` | yes |
| `dist/.nojekyll` | yes |
| `dist/sitemap.xml` | if `url` is set |
| `dist/robots.txt` | if `url` is set |
| `dist/<public files>` | from `public/` |

## Sorting

Entries sort by `sort_by`, then by slug. The default order is descending, which
suits dates written as `YYYY-MM-DD`. Missing values sort as empty strings.
