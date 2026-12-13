---
title: "Deploy to Pages"
ordem: "07"
summary: "GitHub Pages and GitLab Pages with the included pipelines, base_url and caching."
---

`init` writes two files. Both build the site and publish it.

## GitHub Pages

1. Push the project to a repository.
2. Open **Settings → Pages** and set **Source: GitHub Actions**.
3. Push to `main`.

The site appears at `https://<user>.github.io/<repo>/`.

The workflow:

1. checks out the repository;
2. restores the cached CLI;
3. installs the CLI if the cache is empty;
4. picks `base_url`:
   - repository `<owner>.github.io` → `/`
   - any other repository → `/<repo>`;
5. runs `build --base-url "$BASE"`;
6. uploads `dist/` with `actions/upload-pages-artifact`;
7. publishes with `actions/deploy-pages`.

Required permissions are already in the file:

```yaml
permissions:
  contents: read
  pages: write
  id-token: write
```

Private repositories need a paid plan for Pages. The build still runs.

## GitLab Pages

1. Push the project to GitLab.
2. The `pages` job runs on the default branch.

The pipeline:

1. installs the CLI;
2. picks `base_url`: `*.gitlab.io` project → `/`, other projects → `/<project>`;
3. runs `build --base-url "$BASE"`;
4. moves `dist/` to `public/`;
5. exposes `artifacts: paths: [public]`.

GitLab Pages requires the folder named `public/`. That is the only difference
from GitHub.

## CLI variables

| Variable | Framework | Meaning |
| --- | --- | --- |
| `RUSH_GIT` | Rust | Empty → install the published crate. Set → install from this git URL. |
| `TRAILS_GIT` | Python | Empty → `pip install python-on-trails`. Set → install from git. |
| `CACHE_VERSION` | both | Change it to force a fresh CLI install. |

While the CLI is not published, set the variable to the repository:

```yaml
env:
  TRAILS_GIT: https://github.com/you/python-on-trails
```

For a package inside a monorepo, add the subdirectory:

```yaml
TRAILS_GIT: https://github.com/you/trails-and-rush#subdirectory=python-on-trails
```

## Cache

| Host | Rust | Python |
| --- | --- | --- |
| GitHub | `~/.rush-tools` | `~/.cache/pip` |
| GitLab | `.tools/`, `.cargo/` | `.pip-cache/` |

The install runs once. Later pipelines restore the cache and skip it.

## Sitemap and robots

Set the absolute address of the published site:

```toml
url = "https://<user>.github.io/<repo>"
```

`build` then writes `dist/sitemap.xml`, with every page in every language, and
`dist/robots.txt`, which points at it. Without `url`, neither file is written.

## Custom domain

Set the base to the root and add the domain in the host settings:

```toml
base_url = "/"
```

For GitHub, also put a `CNAME` file with the domain in `public/`. It is copied to
`dist/` on every build.
