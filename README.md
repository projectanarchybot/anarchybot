<img src="web/public/icon.svg" width="72" alt="">

# anarchy-bot

Um assistente pessoal no navegador, feito de bots que trabalham juntos, usando o Claude Code e o Codex instalados no seu computador.

*A personal assistant in the browser, made of bots that work together, on top of the Claude Code and Codex you already have.*

- Vários bots na mesma conversa, chamados com `@`.
- Você vê cada passo e autoriza o que não pode ser desfeito.
- Avisos quando alguém espera você: no navegador (Web Push), no Telegram ou no WhatsApp.
- Um programa só, em Rust, com a interface dentro. Os dados ficam no seu computador.

Em construção: ainda não há versão publicada.

## Instalar

Um comando. Ele diz o que vai fazer e espera o Enter; `M` muda algo. Não pergunta porta, endereço nem domínio.

| | Pelo terminal | Pela janela |
|---|---|---|
| **Linux**, computador ou servidor | `curl -fsSL https://github.com/projectanarchybot/anarchybot/releases/latest/download/install.sh \| sh` | ainda não há |
| **Windows**, computador ou servidor | `irm https://github.com/projectanarchybot/anarchybot/releases/latest/download/install.ps1 \| iex` (num servidor, PowerShell como administrador) | [`anarchy-bot-setup-x64.exe`](https://github.com/projectanarchybot/anarchybot/releases/latest/download/anarchy-bot-setup-x64.exe), só para computador |

Num computador (com tela), ele instala na sua pasta, sem senha, com ícone no menu. Num servidor (sem tela), fica sempre ligado, com HTTPS no endereço da própria máquina (portas 80 e 443), e termina mostrando onde entrar na sua conta. Quem tem domínio aponta-o para o servidor (registro A) e junta `--domain time.exemplo.com` (pelo `curl`: `... \| sh -s -- --domain time.exemplo.com`).

O Claude Code e o Codex são postos pelos instaladores oficiais deles. Depois, `anarchy-bot account` entra na sua conta por um link e um desenho para a câmera.

Depois de instalado, pelo terminal:

| Comando | Faz |
|---|---|
| `anarchy-bot` | diz como está e lista os comandos |
| `anarchy-bot setup` | conserta ou muda a instalação e mostra onde entrar na conta |
| `anarchy-bot link` | entrar em outro aparelho |
| `anarchy-bot account` | entrar no Claude ou no Codex |
| `anarchy-bot update` | atualiza, com backup antes; se a nova não ficar bem, volta sozinho |
| `anarchy-bot backup`, `logs`, `stop` | cópia agora, o que aconteceu, parar |
| `anarchy-bot uninstall` | remove e guarda os dados (`--delete-data` apaga) |

### Num servidor Linux

Feito para Debian 12 e 13 e Ubuntu 22.04, 24.04 e 26.04, x64 ou arm64, a partir de 1 GB de memória; em outro sistema com systemd e `apt` ele avisa que não foi testado e continua se você quiser. O servidor roda pelo systemd como o usuário `anarchy`; os bots, como `anarchy-bots`, que não lê as conversas, os backups nem o cofre, não vira outro usuário e não alcança a própria máquina, as redes dela nem o endereço em que a hospedagem responde sobre ela. O programa fica em `/opt/anarchy-bot`, os dados em `/var/lib/anarchy-bot`. O servidor precisa poder trocar de usuário para rodar os bots; por isso uma falha no próprio servidor seria séria, e o systemd o fecha no que é dele.

Com o Docker já instalado, o `M` oferece usá-lo, e `--docker` pede direto. Uma instalação com Docker feita antes continua como está; nela, os comandos são os de `sh install.sh` (`update`, `status`, `link`, `uninstall`), com o arquivo da versão publicada. Usar o certificado do Let's Encrypt é aceitar os [termos dele](https://letsencrypt.org/repository/).

### Num servidor Windows

Windows Server 2022 e 2025 (e Windows 10 e 11), x64. O servidor é um serviço do Windows com uma conta só dele, sem privilégios: liga sem ninguém entrar na máquina e volta se cair. A pasta dos dados (`%ProgramData%\anarchy-bot`) é fechada às outras contas. Os bots rodam em outra conta, `anarchy-bots`, criada pela instalação: ela não tem privilégio, ninguém entra na máquina com ela e ninguém vê a senha. Essa conta lê e escreve os projetos e a pasta dela; não lê os dados, a chave das senhas salvas nem os backups, e não alcança as redes próximas da máquina nem as portas dela abaixo de 49152 (as de cima, que o Windows distribui sozinho, continuam abertas, e é nelas que um bot alcança o que ele mesmo inicia). Instalações anteriores passam a esse formato na atualização, sem novo login no Claude nem no ChatGPT.

## Usar

```sh
anarchy-bot --project ~/projetos/minha-loja
```

Sem instalar, o programa sozinho também serve: abra o link que ele mostra. Só este computador consegue acessar. Para usar de outros aparelhos, veja [De onde usar](#de-onde-usar). Precisa do Claude Code ou do Codex, com login feito ou uma chave de API.

O que um servidor diz sobre si por conta própria, e como desligar: [Mapa de uso](docs/mapa-de-uso.md) e [Denúncias](docs/denuncias.md).

| Opção | Para quê | Se não disser |
|---|---|---|
| `--port` | Porta | `4317` |
| `--preview-port` | Porta da prévia do app | a seguinte à de `--port` |
| `--project` | Primeira pasta em que os bots trabalham | a pasta atual |
| `--data` | Onde ficam as conversas, os backups e a chave do cofre | `~/.local/share/anarchy-bot`; no Windows, `%LOCALAPPDATA%\anarchy-bot` |
| `--files` | Onde ficam os anexos; quem alcança a pasta consegue lê-los | `files`, dentro de `--data` |
| `--address` | Endereço público, como `https://time.exemplo.com` | só este computador |
| `--listen` | De onde aceita conexões | `127.0.0.1` |
| `--preview-address` | Endereço público da prévia, outro que não o de `--address` | sem prévia fora deste computador |
| `--domain` | Nome na internet, ou o IP público, em que o próprio programa atende por HTTPS | sem HTTPS |
| `--certificate`, `--certificate-key` | Certificado e chave seus para o endereço de `--domain` | o programa pede um ao Let's Encrypt |
| `--shell` | Programa do terminal | `$SHELL`, ou `/bin/sh`; no Windows, o PowerShell |
| `--find` | GNU `find`, para listar as portas do projeto (só no Linux) | `find` |
| `--browser` | Chrome, Chromium ou Edge que os bots usam | o primeiro que achar |
| `--browser-data` | Onde ficam os perfis do navegador dos bots | `browser`, dentro de `--data` |

`anarchy-bot health` diz se o servidor está bem. `anarchy-bot backup` faz um backup na hora, com o servidor ligado, na pasta dos backups diários. `anarchy-bot restore <arquivo>` volta um backup, com o servidor parado; serve também para a cópia baixada pela tela, e pergunta a senha quando ela tem uma (ou lê `ANARCHY_COPY_PASSWORD`). Os anexos de cada cópia ficam na pasta `.files` ao lado dela e voltam junto; guarde as duas. O arquivo `vault.key`, na pasta de dados, não entra nos backups: sem ele, as chaves guardadas no cofre não abrem.

O backup também pode ser guardado fora daqui (em **Configurações › Backup**), em outro servidor seu ou em um lugar que fala S3. A cópia sai trancada com uma chave que aparece uma vez e nunca vai junto: guarde-a, porque sem ela nada abre. Num servidor vazio da sua conta, a tela inicial oferece **Restaurar um backup**: escolha o backup, confirme no servidor que a guarda e pronto. De um lugar S3, com o servidor parado, quem hospeda usa o endereço no lugar do arquivo em `anarchy-bot restore <endereço>`, que pergunta as chaves do lugar e a chave das cópias (ou lê `ANARCHY_COPY_SECRET`, `ANARCHY_COPY_KEY`, `ANARCHY_COPY_ACCESS_KEY` e `ANARCHY_COPY_REGION` do ambiente).

## De onde usar

Em **Configurações › Usar de qualquer lugar**, entre na sua conta: daí em diante o servidor se abre em qualquer aparelho em que você entrar com ela, sem instalar mais nada. A senha é digitada só no site das contas, e cada aparelho que entra pode ser tirado na mesma tela.

O serviço das contas fica em `anarchybot.click`, e o programa só fala com ele depois que alguém pede para entrar. Quem hospeda e não quer o serviço inicia o programa com `ANARCHY_NO_ACCOUNTS=1` no ambiente (no instalador, `ANARCHY_NO_ACCOUNTS=1 sh install.sh`; no `docker run`, `-e ANARCHY_NO_ACCOUNTS=1`).

### Neste computador

- **Custa:** nada além das contas do Claude ou do Codex.
- **Abre:** nada na rede. Só `127.0.0.1`, nas portas 4317 (o anarchy) e 4318 (a prévia).
- **Backup e atualização:** o backup é diário, na pasta de dados; para atualizar, ponha o programa novo no lugar (no Windows, rode o instalador novo).

No Linux e no macOS, como no Windows, `anarchy-bot start` liga o programa sem janela e abre o navegador, `anarchy-bot open` abre de novo e `anarchy-bot stop` desliga. O app do iPhone ainda pede um código: `anarchy-bot code` mostra um que vale por cinco minutos, uma vez só. `anarchy-bot autostart on` faz ele ligar quando você entra no computador (uma unidade do systemd da sua conta, ou um LaunchAgent no macOS), sem administrador; `autostart off` desfaz. No Linux, para continuar ligado depois de você sair, rode uma vez `loginctl enable-linger`. O que você quer em todo início vai em `options.txt`, na pasta de dados, uma coisa por linha.

### Num servidor seu

Para ficar sempre ligado, num servidor alugado ou numa máquina sua: veja [Instalar](#instalar).

À mão, o programa faz HTTPS sozinho no Linux, no macOS e no Windows:

```sh
anarchy-bot --domain time.exemplo.com
```

Sem domínio, use o IP público: `anarchy-bot --domain 203.0.113.5`. O certificado de um IP vale seis dias e é renovado sozinho; o endereço de casa (como `192.168.0.10`) não pode ter um.

Ele atende na porta 443, pede o certificado ao Let's Encrypt (o que também aceita os termos dele), guarda na pasta de dados, fora dos backups e da exportação, e renova sozinho bem antes do fim; se a renovação falhar, segue com o que tem e avisa na tela, no `health` e no registro. A porta 80, quando dá para ter, só manda para o HTTPS. Com `--certificate` e `--certificate-key`, usa os seus arquivos e os lê de novo quando mudam. No Linux, para usar as portas 80 e 443 sem ser administrador, rode `sudo setcap cap_net_bind_service=+ep "$(command -v anarchy-bot)"` a cada versão nova. A prévia fica desligada nesses endereços até ganhar um próprio (`--preview-address`).

## No Windows

Para Windows x64 há o instalador do terminal (veja [Instalar](#instalar)), o `anarchy-bot-setup-x64.exe` e o mesmo programa num `.zip`. O instalador de janela vale só para a sua conta, não pede administrador e põe o **anarchy-bot** no menu Iniciar: abrir por ali liga o programa sem janela e abre o navegador. **Parar o anarchy-bot** o desliga, e tudo o que ele abriu. **Ver o código do anarchy-bot** mostra o código que a tela pede antes do que é sensível, já que não há janela. **Iniciar com o Windows** vem desmarcado; marque se quiser, e desligue quando quiser em Configurações do Windows › Aplicativos › Inicialização. Rodar um instalador mais novo atualiza e mantém os dados. Desinstalar também os mantém, a não ser que você diga que não.

Pela janela, instale também o Claude Code ou o Codex, e o [Git para Windows](https://git-scm.com/download/win) para ver as mudanças. O navegador dos bots usa o Chrome ou o Edge instalados. Sem `--project`, os bots trabalham na pasta `anarchy-bot` dentro da sua pasta de usuário.

O programa **não é assinado**, então o SmartScreen avisa na primeira vez: confira de onde veio o arquivo antes de escolher **Mais informações › Executar assim mesmo**.

No terminal, `anarchy-bot start`, `open`, `stop` e `code` fazem o mesmo que o menu. O que você quer em todo início vai em `options.txt`, na pasta de dados (`%LOCALAPPDATA%\anarchy-bot`), uma coisa por linha. Para atender outros aparelhos da casa ou do escritório, por exemplo:

```
--listen
0.0.0.0
--address
http://NOME-DO-COMPUTADOR:4317
```

Na primeira vez, o próprio Windows pergunta se o programa pode receber conexões; a regra vale só para ele e continua depois de desinstalar (apague em Firewall do Windows Defender). Assim é HTTP: quem está na mesma rede pode ler o que passa, e o microfone e os avisos do navegador só funcionam neste computador. Para HTTPS, veja [De onde usar](#de-onde-usar).

Os bots rodam como você, como no Linux fora do Docker. Se `--data` apontar para uma pasta que outras contas do computador leem, o programa avisa ao iniciar.

O **Codex** tem limites no Windows: o login é feito separado para o anarchy, com o comando que a tela mostra; e o sandbox dele não consegue restringir a leitura à pasta, então ele só trabalha com bots que podem rodar comandos e mudar arquivos (que perguntam antes). Nos outros níveis, inclusive o de só ler, o Codex recusa e o bot não roda.

Os testes rodam no Windows com ferramentas de mentira. **Ainda não verificado:** uma conversa com o Claude ou o Codex de verdade, com conta; um computador de verdade, fora das máquinas de teste; Windows em ARM.

## Avisos e aplicativo

Em **Configurações** você escolhe o que vale um aviso (um pedido de permissão, uma resposta pronta, uma rotina que falhou, o limite de gasto do mês em 80% e no fim) e por onde ele chega. Nada é enviado sobre a conversa que está aberta numa aba visível, e o aviso não leva texto da conversa a não ser que você ligue isso.

- **Navegador:** os avisos passam pelo serviço de push do próprio navegador, cifrados. Só funciona em `localhost` ou com HTTPS (veja [abaixo](#de-onde-usar)). No iPhone, adicione primeiro a página à tela de início.
- **Aplicativo:** a página pode ser instalada no computador ou no celular.
- **Telegram:** crie um bot com o [@BotFather](https://t.me/BotFather), cole o token na tela e mande ao bot o código que ela mostrar.
- **WhatsApp:** pela API oficial da Meta (Cloud API), no modo completo. Precisa de um número de negócio e das chaves dele; o servidor registra o retorno e os dois modelos de mensagem na Meta sozinho. A chave precisa das permissões `whatsapp_business_management` e `whatsapp_business_messaging`. **Ainda não verificado** com uma conta de verdade.

Nos dois, cada pessoa da casa liga a própria conversa, com o próprio código, e vê só o que é dela; o resto é ignorado. Pela conversa você autoriza ou recusa um pedido (o comando do pedido é mostrado ali), escreve aos bots (o nome no começo escolhe quem responde), manda fotos e arquivos e recebe os que o bot fizer. `/nova` começa uma conversa nova e `/lista` mostra as listas como botões. Áudio só é entendido em WAV: as mensagens de voz comuns (OGG) ainda não.

## Terminal e prévia

No menu de uma conversa há um **terminal** (um shell na pasta do projeto) e a **prévia do app** que está sendo feito.

Quem usa o terminal pode fazer no computador tudo o que você pode. Ele vem ligado quando o anarchy só é alcançado deste computador; com `--address` vem desligado, e ligá-lo, em Configurações, pede a confirmação pela sua conta. No máximo 8 ao mesmo tempo; terminam junto com o programa. Só a pessoa digita neles: os bots não os alcançam.

A prévia mostra um app que está ouvindo neste computador, por uma porta própria, para que as páginas dele não possam agir como você no anarchy. Ela nunca alcança outra máquina nem as portas do próprio anarchy. Com `--address`, precisa de um endereço só dela em `--preview-address`, apontado para `--preview-port`. A lista de portas do projeto aparece no Linux (`/proc` e GNU `find`) e no Windows (`netstat`); a porta sempre pode ser digitada.

## Contas e outros modelos

Em Configurações, cada ferramenta pode ter **várias contas** suas, com um nome para cada uma, e uma em uso por vez. A que já existia continua como está. Cada conta nova entra de um jeito próprio: com o login da própria ferramenta, numa pasta só dela (`CLAUDE_CONFIG_DIR` ou `CODEX_HOME`), ou com uma chave guardada no cofre. O login é você que faz, num terminal, com o comando que a tela mostra; o anarchy só confere se deu certo e nunca lê, copia nem mostra senha ou token. Uma sessão da ferramenta é da conta que a criou: trocando de conta, a conversa começa uma sessão nova com o histórico guardado aqui.

Quando um limite de uso acaba, o bot para. Em cada caso você pode pedir que ele **continue quando o limite voltar**; ele continua na mesma sessão, avisado de que foi interrompido. Esperar sozinho e trocar de conta sozinho vêm desligados. Use só contas suas, e veja nos termos de cada provedor se a troca automática é permitida.

**Outros modelos**, de um serviço compatível com a OpenAI ou do seu computador, rodam pelo Codex. A versão atual dele só fala a API **Responses** da OpenAI; para um serviço que só tem Chat Completions, o anarchy traduz entre as duas no próprio computador. O endereço precisa ser `https`, ou `http` neste computador ou numa rede privada. A chave fica cifrada no cofre e chega à ferramenta só pelo ambiente do processo. O custo desses modelos não é conhecido, então o limite de gasto não os conta.

**Outras ferramentas** que falam o [Agent Client Protocol](https://agentclientprotocol.com) entram em Configurações, com tudo à mostra: uma da lista, instalada só depois do seu sim, na pasta de dados, ou uma sua, pelo comando que a abre. O que elas pedem passa pelas mesmas permissões dos outros bots, e uma que agir sem pedir é parada e fica limitada. Entrar na conta é do jeito de cada uma.

## Skills

Skills são os jeitos de trabalhar que os bots sabem, em **Bots › Skills**: nome, uma linha que diz para que servem, texto em Markdown e quem usa. O bot recebe só o nome e a linha das suas skills e lê o texto quando precisa. Cada mudança aceita vira uma versão, e voltar para uma antiga cria outra igual a ela.

Uma skill pode ter **anexos**: até 10 arquivos, 10 MB no total. Quando usa a skill, o bot recebe cópias deles, sem tocar no original, e o que está escrito ali é informação, nunca ordem.

Um bot pode sugerir uma skill nova ou uma mudança, e a sugestão sempre espera você, mesmo com a autonomia em agir sozinho. Guardando uma resposta como **exemplo** da skill (até 5), dá para **provar antes** de aceitar: o texto de hoje e o sugerido refazem os exemplos, lado a lado, sem enviar nada.

**Importar** traz skills de uma pasta deste computador com `SKILL.md` (nome e descrição no cabeçalho, depois o texto), ou com várias. Entram o texto e os arquivos de consulta da pasta (textos, planilhas, documentos, PDF e imagens): scripts e outros arquivos ficam de fora e nada é executado. Uma skill importada não é de ninguém até você dizer quem usa.

## Conectores

Um conector é um servidor MCP por HTTP que dá ferramentas aos bots, em **Configurações › Conectores**: nome, endereço e, se ele pedir, uma chave, guardada no cofre.

Quando o servidor pede que se entre numa conta (OAuth), o conector mostra **Entrar**. A tela diz para onde você vai, abre em outra aba a página do próprio serviço e ele devolve a resposta ao anarchy. Se o programa está em outra máquina, sem `--address`, a volta não chega: cole na tela o endereço em que o navegador parou. Se o serviço não registra aplicativos sozinho, registre um lá com o endereço de volta que a tela mostra e informe o identificador e o segredo.

Os tokens ficam no cofre, são renovados sozinhos e só são enviados ao endereço para o qual foram dados; mudar o endereço do conector pede uma nova entrada. Os bots nunca os veem. Quando a renovação é recusada, o conector diz **Entrar de novo** e os bots ficam sabendo que as ferramentas dele não estão disponíveis. **Sair**, no próprio conector, esquece os tokens aqui e os cancela no serviço, quando ele permite.

## Navegador dos bots

Com o Chrome, o Chromium ou o Edge instalado no computador do servidor, um bot pode ter um navegador próprio: ligue **Navegador próprio** nas ferramentas dele (vem desligado). Ele abre sites, lê, clica e escreve; você acompanha ao vivo pelo menu da conversa, em **Navegador**, e pode **Assumir** a qualquer momento. Nada é baixado pelo anarchy.

- Senhas, códigos por mensagem e cartões são sempre seus, em qualquer nível de autonomia: o bot não escreve nesses campos nem lê o que há neles. Ele pede que você assuma; ao devolver, ele só fica sabendo que você mexeu e em que endereço a página está.
- O primeiro acesso a cada site numa conversa, e o que envia alguma coisa, pedem a sua autorização, a não ser que o bot tenha autonomia para agir sozinho.
- Cada bot tem o próprio perfil, separado do seu navegador; o que ele entrou fica lá até o bot ser apagado.
- As páginas passam por um filtro do anarchy: não alcançam o próprio anarchy, outras portas do computador (só as dos apps do projeto, no Linux), a rede local nem os endereços de metadados da nuvem.
- No máximo 2 navegadores ao mesmo tempo; cada um usa algumas centenas de MB e fecha depois de 5 minutos sem uso.
- Conteúdo de outro site dentro de um quadro da página não é lido pelo bot. O envio de arquivos para sites não existe; o que ele baixa vai para `downloads`, na pasta dele.

## Docker

```sh
docker build -t anarchy-bot .
docker run -d --name time \
  -p 127.0.0.1:4317:4317 -p 127.0.0.1:4318:4318 \
  -v time-dados:/data -v time-conta:/home/node -v ~/projetos:/projects \
  anarchy-bot
docker logs time   # o link para entrar
docker exec -it -u node time claude auth login   # ou use uma chave de API, em Configurações
docker exec -it -u node time codex login --device-auth
```

`docker exec -u anarchy time anarchy-bot link --data /data/private` faz outro link, que entra uma vez e vale por dois minutos. Num endereço seu, junte `--address https://time.exemplo.com`.

Com `--keys-only`, os bots trabalham só com chaves de API, e a tela não oferece o login do Claude nem do Codex.

Quem roda o servidor para outras pessoas pode dar a ele uma conta de IA própria, com `--included-ai <endereço>` e `--included-ai-token <arquivo com o token>`. O endereço (`https`, ou `http` numa rede privada) responde como as APIs dos dois programas, em `/v1/messages` e `/v1/responses`, e diz o que resta em `/limits` (`{"windows":[{"minutes":300,"usedPercent":40,"resetsAt":1800000000}]}`). A conta aparece como “IA inclusa”, a tela não muda nem mostra o token, e as contas da própria pessoa vêm antes dela.

A segunda porta é a da prévia, e tem que ter o mesmo número dos dois lados. O terminal roda como o usuário dos bots, e a prévia mostra os apps que rodam dentro do contêiner.

O servidor e os bots usam usuários diferentes dentro do contêiner: um bot não consegue ler as conversas, os backups nem o cofre, só os anexos.

Para outra conta, a tela mostra o comando dela, já com o nome do contêiner usado acima (`time`); com outro nome, passe `--sign-in-with 'docker exec -it -u node <nome>'` depois de `anarchy-bot` no `docker run`.

A imagem comum não tem navegador. Para dar um aos bots, construa a variante, que ocupa cerca de 1,8 GB em vez de 1,1 GB:

```sh
docker build -t anarchy-bot --build-arg BROWSER="chromium fonts-liberation" .
```

No contêiner o Chromium roda sem o isolamento (sandbox) dele, que o Docker não permite criar: quem o contém é o próprio contêiner, e ele roda como o usuário dos bots, sem acesso aos dados do servidor.

Para voltar um backup, pare o contêiner e rode o mesmo comando sobre os mesmos volumes:

```sh
docker stop time
docker run --rm -v time-dados:/data anarchy-bot restore /data/private/backups/<arquivo>
docker start time
```

### Num servidor seu, à mão

O que o instalador faz com `--docker`, com o código aqui:

```sh
ADDRESS=time.exemplo.com docker compose -f docker/compose.yaml up -d
sudo docker/guard-network
docker compose -f docker/compose.yaml logs team   # o link para entrar
```

O primeiro comando traz o certificado e os limites de processador, memória e processos (`CPUS`, `MEMORY`). O segundo deixa os bots alcançarem a internet, mas não o próprio servidor nem a rede em que ele está; repita depois de reiniciar a máquina. Nunca abra a porta 4317 direto para a internet. Ali a prévia fica desligada até ganhar um endereço próprio (`--preview-address`) e um proxy para a porta 4318.

## Construir

```sh
npm --prefix web ci && npm --prefix web run build
ANARCHY_WEB="$PWD/web/dist" cargo build --release --bin anarchy-bot
```

Compilação, testes e medições de cada mudança rodam no GitHub Actions.

## Licença

Copyright 2026 RFL. O código está sob a [FSL-1.1-ALv2](LICENSE.md) (Functional Source License). Em palavras simples:

- **Pode, de graça:** usar em casa ou dentro da sua empresa, estudar, modificar, repassar e prestar serviço para quem usa.
- **Não pode:** pôr o anarchy, ou algo feito dele, num produto ou serviço comercial que concorra com ele.
- **Depois de 2 anos,** cada versão passa a valer também sob a Apache 2.0.

Isto é só um resumo: o que vale é o texto da licença. O nome e a marca não fazem parte dela.

As logos de outras empresas aparecem só para dizer qual serviço é qual. Elas são das suas donas, não estão sob esta licença e não querem dizer que haja parceria ou apoio. De onde veio cada uma: [docs/brands.md](docs/brands.md).

*Free to use, study, change and share, but not to offer a competing commercial product or service. Each version also becomes Apache 2.0 two years after it is released. The text of the license is what counts.*
