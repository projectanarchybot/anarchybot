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
5. **Nenhum comando, nunca (usuário, 31/12/2026):** instalar, atualizar, consertar, entrar, restaurar e remover é por botão na tela, ou sozinho. Nenhuma tela, aviso, resposta de bot ou ajuda mostra comando para copiar, manda abrir terminal, editar arquivo nem olhar código na janela do programa. A única exceção é a primeira linha que põe o programa numa VPS sem tela.
6. **Falta o botão? Construir o botão.** Não se entrega texto explicando como fazer à mão no lugar dele. O teste que procura comandos nas telas não é afrouxado.

## Linguagem

Decisão do usuário em 01/01/2027. Vale para todo texto e toda fala, nas três línguas.

1. Profissional, clara, direta e cordial, com "você". Sem gíria, piada, diminutivo, exclamação nem bordão.
2. Um bot não é pessoa nem bicho: não pensa, não dorme, não acorda. Ele processa, executa, está ativo ou em pausa.
3. Um nome para cada coisa: Provedor de IA, Conectar, Solicitação de aprovação, Consumo, Backup, Equipe, Configurações.
4. Erro diz o que aconteceu e o que fazer, sem pedido de desculpa e sem culpar a pessoa.
5. `web/src/lib/words/language.test.ts` barra as palavras proibidas e não é afrouxado.

## Código limpo, sem repetição

1. **Procurar antes de criar.** Antes de escrever função, componente, tipo, cor ou texto, buscar no projeto se já existe algo que sirva.
2. **Se existe e dá para aproveitar, aproveitar.** Se falta pouco, ampliar o que existe em vez de fazer outro parecido.
3. **Duplicar só com necessidade real**, quando juntar deixaria o código mais lento ou mais difícil de entender. O motivo fica num comentário no local.
4. **Uma fonte para cada coisa:** cores e medidas em `web/src/app.css`, textos em `web/src/lib/words/` (um arquivo por idioma; os do que abre depois da primeira tela, em `words/pages/`), peças de interface em `web/src/ui/`, contrato com o servidor em `web/src/lib/protocol.ts`.
5. **Nada sem uso:** apagar código morto, comentado ou feito "para o futuro".
6. **Nomes que explicam** e arquivos com um assunto só. Comentário diz o porquê, não o quê.
7. O GitHub Actions reprova trecho copiado (`jscpd`, limite zero).

## Skills obrigatórias

Decisão do usuário em 26/12/2026. Ler a skill antes da etapa, não depois. Quem entrega diz quais usou e mostra a prova.

| Etapa | Skill |
|---|---|
| Antes de escrever função nova ou conserto | `test-driven-development` |
| Escrever Rust | `rust-best-practices`, `rust-testing` |
| Escrever tela | `svelte5-best-practices`, `unhappy-paths` |
| Teste de navegador | `playwright-best-practices` |
| Desenhar e revisar tela | `ux-heuristics`, `refactoring-ui`, `accessibility` |
| Reler antes de enviar | `clean-code`, `dry-refactoring` |
| Um teste falhou | `systematic-debugging`; achada a causa, `variant-analysis` |
| Antes de dizer que está pronto | `verification-before-completion` |

- **Vale este arquivo** quando uma skill o contrariar: desempenho vem primeiro, em Rust os erros são `Result`, e compilar e testar é só no GitHub.
- **Teste antes do código, aqui:** o teste é escrito primeiro e diz que defeito ele pega. Vê-lo falhar no GitHub só é preciso no conserto de um defeito. Código já escrito não se apaga para recomeçar.
- **Prova, aqui:** o resultado do GitHub no commit exato que se entrega. O que ainda está na fila é dito como não verificado.

## Design: sempre pelo OpenPencil local

Toda prévia, tela nova, mudança visual de tela e o design system passam primeiro pelo [OpenPencil](https://openpencil.dev/) instalado nesta máquina, pelas ferramentas MCP `open-pencil`.

1. Desenhar ou atualizar a tela no OpenPencil antes de escrever o código.
2. Mostrar ao usuário e esperar a aprovação.
3. Só então implementar em Svelte, seguindo o desenho aprovado.
4. Cores, tipografia, espaçamento e componentes do design system vivem no documento do OpenPencil; o código segue esses valores.
5. Não usar outra ferramenta de prévia no lugar (HTML avulso, artefatos, imagens geradas). Se o OpenPencil local não responder, avisar o usuário em vez de trocar de ferramenta.

## Documentos

- `docs/skills.md`: skills instaladas, com origem e licença
