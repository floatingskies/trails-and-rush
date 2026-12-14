---
title: "Avisos e problemas"
ordem: "12"
summary: "O que cada aviso significa, e como resolver os erros mais comuns."
---

Os avisos vão para a saída de erro. O build continua, e o código de saída fica
`0`. Um aviso não é uma falha, mas vale conferir antes de publicar.

## Avisos do build

| Aviso ou erro | Causa | Correção |
| --- | --- | --- |
| `no config/routes.toml` | O comando rodou fora de um site. | Entre na pasta do site ou rode `init`. |
| `route ... points to the missing controller` | A rota aponta para um controller que não existe. | Crie `app/controllers/<nome>.toml` ou corrija `controller`. |
| `controller ... uses the missing model` | `collection` aponta para um modelo que não existe. | Crie `app/models/<nome>.toml`. |
| `route ... has parameters but controller ... has no collection` | Rota com `:slug` sem fonte de dados. | Adicione `collection = "..."` ou `dynamic_only = true`. |
| `... is marked dynamic_only ... NOT exported` | Esperado: a rota precisa de servidor. | Nada, se a página não deve ser estática. |
| `skipped ...: entry ... has no <param> value` | O front matter não tem o campo usado no caminho. | Adicione o campo ou renomeie o parâmetro. |
| `duplicate output path` | Duas entradas geram a mesma URL. | Renomeie um arquivo ou torne o campo único. |
| `view ... not found` | `template` aponta para um arquivo que não existe. | Confira o caminho dentro de `app/views/`. |
| `unterminated front matter` | Um `.md` abre `---` e não fecha. | Adicione o `---` final. |
| `navigation route ... was not rendered` | Uma rota com `nav = true` falhou. | Corrija o aviso acima dela ou remova a rota. |

## Problemas comuns

| Sintoma | Correção |
| --- | --- |
| `rush: command not found` | `cargo install --path rust-on-rush`, ou use `cargo run --`. |
| `trails: command not found` | Ative o ambiente: `source python-on-trails/.venv/bin/activate`. |
| Porta 4000 ocupada | `serve -p 8080`. |
| Estilos e links quebram só no Pages | `base_url` errado. Use `/repo` ou `--base-url /repo`. |
| O site mostra uma lista de arquivos | `dist/` não foi construído ou foi servido da pasta errada. |
| Página antiga continua no ar depois de apagar o arquivo | A CI não rodou. Faça outro push; o build apaga o que não é mais gerado. |

## Antes de publicar

- Rode o build e leia todos os avisos.
- Abra a página inicial e uma página de post com o subcaminho certo.
- Confira `sitemap.xml` e `robots.txt` quando `url` estiver definida.
