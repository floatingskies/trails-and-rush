---
title: "Project structure"
ordem: "03"
summary: "What every folder does, and which file answers which question."
---

A site is a plain folder. There is no database, no hidden state, and no
generated code that you did not ask for.

```
my-site/
├── config/routes.toml        routes, title, base_url
├── app/
│   ├── controllers/          one TOML file per route
│   ├── models/               one TOML file per collection
│   └── views/
│       ├── layouts/          application.html
│       ├── partials/         nav, footer
│       └── pages/            one template per page
├── content/
│   ├── posts/*.md            collection entries
│   └── pages/*.md            Markdown used by a controller
├── public/                   assets copied as-is
├── dist/                     build output
├── .github/workflows/deploy.yml
└── .gitlab-ci.yml
```

## Who decides what

| Question | Answer file |
| --- | --- |
| Which URL exists? | `config/routes.toml` |
| Which template renders it? | `app/controllers/<name>.toml` |
| Which data does it get? | the same controller (`collection`, `content`) |
| Where do entries live? | `app/models/<name>.toml` |
| What is one entry's URL? | the model `route` |
| What does the page look like? | `app/views/` |

That is the whole convention. The file name of a controller is the name used in
the route table. Nothing else is configured.

## The route table

```toml
[[routes]]
path = "/about"
controller = "about"
title = "About"
nav = true
```

`nav = true` adds the route to the menu. `title` is the menu label and the
default page title.

## The controller

```toml
template = "pages/about.html"
collection = "posts"                 # optional data
content = "content/pages/about.md"   # optional Markdown
```

## The model

```toml
source = "content/posts"
route = "/posts/:slug"
sort_by = "date"
order = "desc"
```

## Assets

Files in `public/` are copied to the root of `dist/`. Use
`public/assets/style.css` and link it with `{{ url('/assets/style.css') }}`.

## Output

Each route becomes a folder with an `index.html`. That gives clean URLs without
`.html`. `404.html` is always written at the root.
