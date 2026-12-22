# anarchy-bot

Time de agentes de IA que usa Claude Code e Codex, acessado pelo navegador.

## Regras

- **Prioridade: desempenho.**
- **Stack:** Svelte 5 + TypeScript + Vite + Tailwind v4 no frontend; Rust (`tokio`, `axum`, SQLite) no backend, sem Node em produção.
- **Código próprio:** não copiar nem traduzir código, prompts, textos, esquema de banco ou visual de outros produtos.
- **Repositório público:** nunca enviar chaves, dados pessoais, estudos ou planos do produto. Conferir `git status` antes de cada commit.
- **Compilação e testes só no GitHub:** nesta máquina só se escreve o código. Compilar, clippy, testes, medições e pacotes rodam no GitHub Actions (`.github/workflows/`). Não rodar `cargo build`, `cargo check`, `cargo test`, `vite build` nem equivalentes aqui: enviar a branch e ler o resultado no Actions.
- **Idioma:** falar com o usuário em português do Brasil.

## Design: sempre pelo OpenPencil local

Toda prévia, tela nova, mudança visual de tela e o design system passam primeiro pelo [OpenPencil](https://openpencil.dev/) instalado nesta máquina, pelas ferramentas MCP `open-pencil`.

1. Desenhar ou atualizar a tela no OpenPencil antes de escrever o código.
2. Mostrar ao usuário e esperar a aprovação.
3. Só então implementar em Svelte, seguindo o desenho aprovado.
4. Cores, tipografia, espaçamento e componentes do design system vivem no documento do OpenPencil; o código segue esses valores.
5. Não usar outra ferramenta de prévia no lugar (HTML avulso, artefatos, imagens geradas). Se o OpenPencil local não responder, avisar o usuário em vez de trocar de ferramenta.

## Documentos

- `docs/skills.md`: skills instaladas, com origem e licença
