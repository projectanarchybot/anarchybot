# anarchy-bot

Assistente pessoal feito de bots, que usa Claude Code e Codex, acessado pelo navegador.

## Regras

- **Prioridade: desempenho.**
- **Stack:** Svelte 5 + TypeScript + Vite + Tailwind v4 no frontend; Rust (`tokio`, `axum`, SQLite) no backend, sem Node em produção.
- **Código próprio:** não copiar nem traduzir código, prompts, textos, esquema de banco ou visual de outros produtos.
- **Repositório público:** nunca enviar chaves, dados pessoais, estudos ou planos do produto. Conferir `git status` antes de cada commit.
- **Compilação e testes só no GitHub:** nesta máquina só se escreve o código. Compilar, clippy, testes, medições e pacotes rodam no GitHub Actions (`.github/workflows/`). Não rodar `cargo build`, `cargo check`, `cargo test`, `vite build` nem equivalentes aqui: enviar a branch e ler o resultado no Actions.
- **Idioma:** falar com o usuário em português do Brasil.

## Prioridade: o design e os fluxos estão travados

Decisão do usuário em 22/12/2026. Vale acima das skills, das referências e da preferência de quem escreve.

1. **Não mexer no que foi aprovado:** cores, tipografia, espaçamento, componentes, casca, posição das coisas e textos das telas aprovadas ficam como estão. Só mudam quando o usuário pedir aquela mudança.
2. **Não quebrar nem alterar fluxo:** o caminho que a pessoa já faz (clicar, abrir, confirmar, voltar) continua igual depois de qualquer mudança. Os testes dos fluxos existentes não são afrouxados para o código novo passar.
3. **Função nova se adapta ao projeto, nunca o contrário:** quando o usuário mandar uma função, exemplo, vídeo ou código de fora, trazer a ideia para o nosso visual (peças de `web/src/ui/`, valores de `web/src/app.css`, a casca e os apps que existem) e para o nosso código (arquitetura, contrato, nomes e regras deste arquivo). Não trazer junto o visual nem a estrutura de onde ela veio.
4. **Tela nova** usa só o design system aprovado e entra em um lugar que já existe na casca.
5. **Se a função não couber sem mudar algo travado,** parar essa parte, mostrar ao usuário o que precisaria mudar e esperar a resposta. Correção de defeito que faz a tela voltar ao desenho aprovado não precisa de pergunta.

## Prioridade: ligar e usar, tudo pela conta

Decisão do usuário em 25/12/2026. Vale para todas as telas, apps, instalação e funções novas.

1. **A pessoa só entra na conta.** Nenhuma tela pede endereço, porta, IP, domínio, código para parear, desenho para a câmera nem "ligar" um aparelho ao outro.
2. **O resto é automático:** achar o servidor, ligar de fora, certificado, porta, rede de casa e consertar quando cai.
3. **Se uma função parece precisar de um desses campos,** o programa descobre ou escolhe sozinho. O que não der para descobrir fica só no terminal, para quem hospeda.
4. O que já existe e ainda pede isso é para ser tirado.

## Código limpo, sem repetição

1. **Procurar antes de criar.** Antes de escrever função, componente, tipo, cor ou texto, buscar no projeto se já existe algo que sirva.
2. **Se existe e dá para aproveitar, aproveitar.** Se falta pouco, ampliar o que existe em vez de fazer outro parecido.
3. **Duplicar só com necessidade real**, quando juntar deixaria o código mais lento ou mais difícil de entender. O motivo fica num comentário no local.
4. **Uma fonte para cada coisa:** cores e medidas em `web/src/app.css`, textos em `web/src/lib/words/` (um arquivo por idioma; os do que abre depois da primeira tela, em `words/pages/`), peças de interface em `web/src/ui/`, contrato com o servidor em `web/src/lib/protocol.ts`.
5. **Nada sem uso:** apagar código morto, comentado ou feito "para o futuro".
6. **Nomes que explicam** e arquivos com um assunto só. Comentário diz o porquê, não o quê.
7. O GitHub Actions reprova trecho copiado (`jscpd`, limite zero).

Skills para isso: `clean-code` e `dry-refactoring` ao escrever e revisar código; `ux-heuristics`, `refactoring-ui` e `accessibility` ao desenhar e revisar telas. Se uma skill contrariar este arquivo, vale este arquivo: desempenho vem primeiro, e em Rust os erros são `Result`.

## Design: sempre pelo OpenPencil local

Toda prévia, tela nova, mudança visual de tela e o design system passam primeiro pelo [OpenPencil](https://openpencil.dev/) instalado nesta máquina, pelas ferramentas MCP `open-pencil`.

1. Desenhar ou atualizar a tela no OpenPencil antes de escrever o código.
2. Mostrar ao usuário e esperar a aprovação.
3. Só então implementar em Svelte, seguindo o desenho aprovado.
4. Cores, tipografia, espaçamento e componentes do design system vivem no documento do OpenPencil; o código segue esses valores.
5. Não usar outra ferramenta de prévia no lugar (HTML avulso, artefatos, imagens geradas). Se o OpenPencil local não responder, avisar o usuário em vez de trocar de ferramenta.

## Documentos

- `docs/skills.md`: skills instaladas, com origem e licença
