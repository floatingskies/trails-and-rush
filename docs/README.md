# Rush & Trails — documentation site

The documentation for both frameworks is itself a site built with **Rust on
Rush**. It is the proof that the conventions scale past a toy example: two
collections, a sticky sidebar, a 404 page and 13 pages of content.

## Build

```bash
# from the repository root
cargo build --release --manifest-path rust-on-rush/Cargo.toml
cd docs
../rust-on-rush/target/release/rush build --base-url /trails-and-rush
```

Local preview:

```bash
cd docs
../rust-on-rush/target/release/rush serve
```

## Structure

```
config/routes.toml        home, guide index, guide entry
app/models/guia.toml      the guide collection
app/views/                layout, sidebar, footer, pages
content/guia/*.md         one file per documentation page
public/assets/style.css   documentation theme
```

The sidebar is a partial. It lists the guide from `items`, so a new Markdown file
in `content/guia/` appears in the menu and in the index with no other edit.

## Deploy

`.github/workflows/pages.yml` at the repository root builds this folder with the
local `rush` binary and publishes `docs/dist` to GitHub Pages at
`https://floatingskies.github.io/trails-and-rush/`.

The base path is set from the repository name. To serve the docs at a root
domain instead, build without `--base-url`.
