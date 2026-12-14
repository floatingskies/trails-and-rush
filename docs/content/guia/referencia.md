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
| `languages` | `[]` | Codes the site is published in. Empty means one language. |
| `default_language` | `"en"` | Language at the root. The others get `/<code>/`. |
| `content_language` | `"en"` | Language of the Markdown content. |
| `[[routes]]` | — | One block per route. |

Route fields:

| Field | Required | Meaning |
| --- | --- | --- |
| `path` | yes | URL path. May contain `:params`. |
| `controller` | yes | File in `app/controllers/`, without `.toml`. |
| `title` | no | Menu label and default page title. |
| `description` | no | Page meta description. |
| `nav` | no (`false`) | Adds the route to the menu. |

## Idiomas

```toml
languages = ["en", "pt", "es", "ja", "zh", "de"]
default_language = "en"
content_language = "en"
```

- O idioma padrão fica nos caminhos normais. Os outros ficam em `/<código>/`.
- `config/locales/<código>.toml` guarda os textos da interface. O template chama
  `{{ t('nav.guide') }}`. Uma chave ausente cai para o idioma padrão e depois
  para a própria chave.
- O contexto tem `lang`, `translated` e `languages` (código, nome, url, ativo)
  para o seletor de idioma e os links `hreflang`.
- O conteúdo fica no idioma de `content_language`. Uma página em outro idioma
  mostra o mesmo texto, com um aviso.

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
| `per_page` | none | Entries per page. The list route grows `/page/2`, `/page/3`. |
| `tags` | none | Path of the tag pages, for example `/tags`. Uses `pages/tags.html` and `pages/tag.html`. |
| `feed` | `false` | Writes `dist/feed.xml` (Atom). Needs `url`. |

## Entry front matter

```markdown
---
title: "Hello"
date: "2026-01-15"
tags: [rust, web]
summary: "Optional. Defaults to the first 160 characters."
---
```

- `slug` is the path inside the content folder: `notes/hello` for
  `content/posts/notes/hello.md`. A `slug:` key wins.
- `url` is the entry path; pass it through `url()`.
- `summary` is filled when absent.
- `draft: true` keeps the entry out of `build`; `serve` still shows it.
- `tags` may be a YAML list or one comma-separated string.
- Any other key is available in templates.

## Context of a list route

| Key | Meaning |
| --- | --- |
| `items` | Entries of this page, or of the tag. |
| `pagination` | `page`, `count`, `paths`, `prev`, `next`. `null` when `per_page` is unset. |
| `tags` | Every tag of the collection: `name`, `slug`, `url`, `count`. |
| `tag` | Name of the tag on a tag page. `null` elsewhere. |
| `feed_url` | Path of `/feed.xml` when a model has `feed = true`. |

## Conteúdo traduzido

Um entry pode ter um arquivo por idioma, ao lado do original:

```text
content/posts/hello.md       # idioma de conteúdo
content/posts/hello.en.md    # inglês
content/posts/hello.ja.md    # japonês
```

O sufixo precisa ser um código de `languages`. O build de cada idioma usa o
arquivo desse idioma. Sem arquivo, usa o original e a página sai com
`translated: false`. O mesmo vale para qualquer coleção, inclusive projetos.

Os arquivos do mesmo entry ficam agrupados pelo slug. Se você declara `slug:` no
front matter, o arquivo conta como o idioma de conteúdo.

## Slug das tags

O endereço de uma tag segue uma regra única nos dois ports:

1. A tag fica em minúsculas.
2. Letra com acento ou ligadura vira a letra base: `Café` → `cafe`, `Ação` →
   `acao`, `São Paulo` → `sao-paulo`. Ligaduras: `æ` → `ae`, `œ` → `oe`,
   `ß` → `ss`.
3. Qualquer outro caractere vira um hífen. Hífens seguidos viram um só.
4. Se não sobrar nada, o slug é `tag`. Exemplo: `日本語` → `tag`.

Se duas tags geram o mesmo slug, a segunda recebe um número na ordem em que
aparece: `cafe` e `cafe-2`.

## Files the build writes

| File | Always |
| --- | --- |
| `dist/index.html` | if route `/` exists |
| `dist/<path>/index.html` | per route |
| `dist/404.html` | yes |
| `dist/.nojekyll` | yes |
| `dist/<list>/page/<n>/index.html` | if `per_page` splits the list |
| `dist/<tags>/index.html` and `dist/<tags>/<tag>/index.html` | if `tags` is set and both views exist |
| `dist/sitemap.xml` | if `url` is set |
| `dist/robots.txt` | if `url` is set |
| `dist/feed.xml` | if `url` is set and a model has `feed = true` |
| `dist/<public files>` | from `public/` |

## Sorting

Entries sort by `sort_by`, then by slug. The default order is descending, which
suits dates written as `YYYY-MM-DD`. Missing values sort as empty strings.

## Build and reload behaviour

- `build` writes a file only when its bytes changed, and deletes files it no
  longer produces. `dist/` always matches the source.
- `serve` re-renders on every request and adds the reload script. The script
  polls a version token and reloads the tab when `content/`, `app/`, `config/`
  or `public/` changes. Those endpoints do not exist in `dist/`.
