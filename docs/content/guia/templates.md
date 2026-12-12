---
title: "Templates and data"
ordem: "05"
summary: "The layout, the blocks, the context variables, and the url() helper."
---

Views use Jinja syntax. Rush uses minijinja; Trails uses Jinja2. The scaffold
only uses tags that both support.

## Layout and blocks

Every page extends `layouts/application.html`:

```html
{% extends "layouts/application.html" %}

{% block title %}Contact · {{ site.title }}{% endblock %}

{% block content %}
  <h1>{{ page.title }}</h1>
{% endblock %}
```

`{% extends %}` must be the first line. The scaffold layout defines two blocks:
`title` and `content`.

Partials live in `app/views/partials/` and are included by path:

```html
{% include "partials/footer.html" %}
```

## Context

| Variable | Type | Contents |
| --- | --- | --- |
| `site.title` | string | Site title from `config/routes.toml`. |
| `site.description` | string | Site description. |
| `site.lang` | string | Value for `<html lang>`. |
| `site.base_url` | string | Normalized base, `/` or `/my-repo`. |
| `page.title` | string | Route title, entry title, or site title. |
| `page.description` | string | Route description, entry summary, or site description. |
| `page.path` | string | Route path, for example `/about`. |
| `page.url` | string | Same path; pass it through `url()`. |
| `nav` | list | `{title, path, url, active}` for menu routes. |
| `items` | list | Entries of the controller collection, sorted. |
| `item` | object | Current entry, on routes with parameters. |
| `content_html` | string | Markdown as HTML. Print with `\| safe`. |
| `collection` | object | `{name, title, count}` when a collection is loaded. |

An entry has all front matter keys plus `slug`, `url` and `summary`.

## Helpers

| Helper | Output with `base_url = "/repo"` |
| --- | --- |
| `{{ url('/about') }}` | `/repo/about` |
| `{{ link_to('About', '/about') }}` | `<a href="/repo/about">About</a>` |

`url()` rules:

- adds the `base_url`;
- adds a missing leading slash;
- leaves `https://`, `mailto:`, `#anchor` and `//host` untouched;
- keeps `?query` and `#hash`;
- collapses double slashes.

Use it in every `href` and `src`.

## Escaping

HTML is autoescaped. A front matter value with `<` prints as text. Markdown is
already HTML, so print it with `safe`:

```html
{{ content_html | safe }}
```

## Lists and empty states

```html
<ul>
  {% for post in items %}
  <li><a href="{{ url(post.url) }}">{{ post.title }}</a></li>
  {% else %}
  <li>No entries yet.</li>
  {% endfor %}
</ul>
```

Both engines support `{% else %}` inside a `for` loop.
