---
title: "Desenvolver os frameworks"
ordem: "14"
summary: "As pastas do repositório, os testes dos dois ports e como o site de docs é construído."
---

## O repositório

```
rust-on-rush/        o port em Rust: src/, tests/, README.md
python-on-trails/    o port em Python: src/trails/, tests/, README.md
docs/                este site, construído com Rush
```

Os dois ports não compartilham código. Eles compartilham as convenções: as
mesmas pastas, as mesmas chaves de configuração e o mesmo contexto de template.

## Testes

**Rust on Rush**

```bash
cd rust-on-rush
cargo test
cargo clippy --all-targets
cargo fmt --check
```

**Python on Trails**

```bash
cd python-on-trails
uv pip install -e ".[dev]"
.venv/bin/python -m pytest
```

As duas suítes cobrem: criação do projeto, `url()` com `/` e `/subpath`, build
completo com URLs limpas e `404.html`, os dois geradores, avisos de
`dynamic_only`, paginação, tags, feed, slugs por pasta e remoção de arquivos
antigos.

## O site de docs

Este site é feito com o próprio Rush:

```bash
cd docs
../rust-on-rush/target/debug/rush serve     # prévia
../rust-on-rush/target/debug/rush build --base-url /trails-and-rush
```

O texto fica em `docs/content/guia/`. Cada arquivo `.md` é uma página. O campo
`ordem` no front matter decide a posição no menu.

## Antes de um pull request

1. Rode a suíte do port que você mudou.
2. Rode `clippy` e `fmt --check` se mexeu no Rust.
3. Atualize `docs/content/guia/` quando a mudança alterar o comportamento.
4. Não deixe `dist/` nem arquivos temporários no diff.
