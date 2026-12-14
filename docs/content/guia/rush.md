---
title: "Rust on Rush"
ordem: "09"
summary: "The Rust port: one binary, small dependencies, and the same conventions."
---

`rush` is a single binary. It installs the site, serves it and builds it. No
runtime is shipped with the output.

## Source layout

```
rust-on-rush/
├── Cargo.toml
├── src/
│   ├── main.rs        CLI
│   ├── config.rs      routes, controllers, models
│   ├── content.rs     front matter and Markdown
│   ├── render.rs      minijinja environment and helpers
│   ├── site.rs        render and build
│   ├── server.rs      rush serve
│   ├── scaffold.rs    init and generators
│   └── url.rs         base_url resolution
├── scaffold/          files written by init
└── tests/integration.rs
```

## Dependencies

| Crate | Use |
| --- | --- |
| `clap` | CLI parsing |
| `minijinja` | Jinja-style templates |
| `serde`, `serde_json`, `toml`, `serde_yaml` | config and front matter |
| `pulldown-cmark` | Markdown to HTML |
| `walkdir` | file traversal |
| `tiny_http` | development server |

## Install and run

```bash
cargo install --path rust-on-rush
rush init my-site
cd my-site
rush serve
rush build --base-url /my-site
```

Without installing:

```bash
cargo run --manifest-path rust-on-rush/Cargo.toml -- build
```

## Behaviour notes

- Template errors stop the build with a readable message and the file name.
- Front matter must be a YAML mapping between `---` lines.
- Entries with `draft: true` are skipped by `build` and shown by `serve`.
- `url` in the config writes `sitemap.xml` and `robots.txt`.
- `build` writes only changed files and removes what it no longer produces.
- Warnings go to standard error; the exit code stays `0`.

## Tests

```bash
cd rust-on-rush
cargo test
cargo clippy --all-targets
cargo fmt --check
```

The suite covers project creation, `url()` with `/` and `/subpath`, a full
`dist/` build, the generators, `dynamic_only` warnings and stale file removal.
