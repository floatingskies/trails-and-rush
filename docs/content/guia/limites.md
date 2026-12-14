---
title: "Limites"
ordem: "13"
summary: "O que está pronto, o que não está, e por que os frameworks continuam pequenos."
---

Os dois frameworks são pequenos de propósito. Uma pasta com convenções resolve
um site pessoal, um blog e uma documentação. Não resolve tudo.

## O que está pronto

| Recurso | Como funciona |
| --- | --- |
| Recarga no navegador | O `serve` injeta um script. A aba recarrega quando um arquivo muda. Só existe no `serve`. |
| Paginação | `per_page` no modelo cria `/posts/page/2` e enche `pagination` no template. |
| Páginas de tags | `tags = "/tags"` cria `/tags` e `/tags/<tag>`. Precisa de `pages/tags.html` e `pages/tag.html`. |
| Feed Atom | `feed = true` escreve `dist/feed.xml`. Precisa de `url`. |
| Sitemap e `robots.txt` | Escritos quando `url` está definida. |
| Build incremental | Grava só o arquivo cujo conteúdo mudou e apaga o que não é mais gerado. |
| Idiomas | O idioma padrão fica na raiz. Os outros ficam em `/<código>/`. |

## O que não existe

- **Um site por pasta.** Não há multisite dentro do mesmo projeto.
- **Formulário que envia, sessão ou banco.** A saida é estática. Tudo que precisa
  de servidor fica para o provedor ou para um serviço externo.
- **Servidor para produção.** O `serve` escuta em `127.0.0.1` e não é protegido
  para a internet.
- **Cache de renderização entre builds.** O build renderiza todas as páginas e
  só evita a escrita quando o conteúdo é igual.

## Por que continuar pequeno

Cada recurso novo é uma decisão que o autor do site perde. Enquanto o framework
só lê uma pasta, você pode abrir o projeto em qualquer editor, entender a saída
e trocar de ferramenta sem reescrever nada.

Se precisar de mais, escreva no seu próprio controller ou view. A linguagem
inteira está disponível ali.
