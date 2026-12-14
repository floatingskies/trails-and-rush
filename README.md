# Trails & Rush

Two static site generators with the same conventions.

| Framework | Language | Command | Folder |
| --- | --- | --- | --- |
| **Rust on Rush** | Rust 1.75+ | `rush` | [`rust-on-rush/`](rust-on-rush/README.md) |
| **Python on Trails** | Python 3.10+ | `trails` | [`python-on-trails/`](python-on-trails/README.md) |

You write routes in TOML, views in HTML and content in Markdown. `build` writes
clean URLs into `dist/`, ready for GitHub Pages and GitLab Pages.

## Quick start

**Rust on Rush**

```bash
cd rust-on-rush
cargo install --path .
rush init my-site
cd my-site
rush serve      # http://127.0.0.1:4000
rush build      # dist/
```

**Python on Trails**

```bash
cd python-on-trails
uv venv && uv pip install -e .
trails init my-site
cd my-site
trails serve    # http://127.0.0.1:4000
trails build    # dist/
```

## Documentation

The full guide is at <https://floatingskies.github.io/trails-and-rush/>. The
source is in [`docs/content/guia/`](docs/content/guia/).

| Page | What it covers |
| --- | --- |
| [Install](docs/content/guia/instalacao.md) | Requirements, install, check the command. |
| [Start a site](docs/content/guia/comecar.md) | Create, preview, change, build. |
| [Project structure](docs/content/guia/estrutura.md) | What each folder does. |
| [CLI](docs/content/guia/cli.md) | Commands, flags, generators, exit codes. |
| [Templates](docs/content/guia/templates.md) | Layout, blocks, context, helpers. |
| [Routes](docs/content/guia/rotas.md) | Clean URLs, parameters, 404, subpaths. |
| [Deploy](docs/content/guia/deploy.md) | GitHub Pages, GitLab Pages, custom domain. |
| [Reference](docs/content/guia/referencia.md) | Every field of the config, models and entries. |
| [Safety](docs/content/guia/seguranca.md) | Sitemap, drafts, escaping, preview headers. |
| [Warnings](docs/content/guia/avisos.md) | What each warning means and how to fix it. |
| [Limits](docs/content/guia/limites.md) | What is built in and what is not. |
| [Develop](docs/content/guia/desenvolvimento.md) | Run the tests and build this documentation. |

A live example: [Float on Trails](https://floatingskies.github.io/float-on-trails/),
a blog built with Python on Trails.

## License

MIT.
