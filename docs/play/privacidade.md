# anarchy — política de privacidade

[English](privacy.md) · Última mudança: 01/01/2027

Esta é a política de privacidade do **anarchy**, o app de Android (celular e relógio Wear OS), o app de iPhone e o programa com que eles conversam, todos do projeto de código aberto [anarchy-bot](https://github.com/projectanarchybot/anarchybot).

## Em poucas palavras

O anarchy é um cliente do **seu próprio servidor**: o programa roda num computador de que você, ou alguém que você conhece, cuida. O projeto não recebe nada do que você escreve, fala ou mostra, a não ser o que você denunciar ([abaixo](#denunciar-uma-resposta)). O app não tem propaganda nem biblioteca de análise de uso.

## A sua conta

Para entrar sem digitar onde o seu servidor está, o serviço de contas do projeto guarda o seu e-mail, a sua senha (só a prova dela) e quais computadores são seus. Ele não vê o que passa entre o seu celular e o seu servidor. Você pode apagar a conta no site onde a criou.

O app de iPhone, quando você abre as configurações dele ou quando ele é mais antigo que o servidor, pergunta à App Store, da Apple, se há uma versão mais nova dele, dizendo só qual é o app e o país do aparelho.

## O que fica no seu celular

O endereço do seu servidor e a chave da sessão deste aparelho, as suas escolhas (idioma, tema, trava), o necessário para desenhar as telas e os widgets, e o que você escreveu sem rede, até ser enviado. A cópia de segurança do sistema para o app fica desligada. **Sair deste servidor**, em Configurações, apaga o servidor do aparelho.

## O que vai para o seu servidor

Só para o servidor do endereço que você informou:

- o que você escreve, os arquivos e fotos que anexa e o que compartilha com o app a partir de outros apps;
- o que você preenche para ligar um e-mail ou uma agenda (endereço, senha) e os e-mails que escreve na tela de e-mail;
- o que você fala: mensagens de voz e ligações. A fala vira texto num programa do próprio servidor;
- o que a câmera vê durante uma ligação, só enquanto o botão dela está ligado. Ler o código de um servidor com a câmera fica no celular;
- a sua localização, só quando um bot pede e você aprova aquele pedido, arredondada para a cidade, o bairro ou a rua, conforme o pedido;
- o necessário para avisar você (o endereço que o seu serviço de avisos dá a este celular).

Pela internet a conexão é cifrada (HTTPS). Um servidor da rede de casa pode ser acessado por HTTP sem cifra; o app recusa HTTP sem cifra para qualquer outro endereço.

Quem cuida do servidor consegue ler o que fica nele. Outras pessoas do mesmo servidor veem as conversas que dividem com você.

## O que vai para a inteligência artificial

Os bots respondem pelo **Claude Code** (Anthropic) ou pelo **Codex** (OpenAI), com a conta ligada naquele servidor. O que um bot precisa para responder sai do servidor para essa empresa, sob os termos daquela conta: as suas mensagens, anexos, imagens e o que o bot lê para ajudar (a memória dele, arquivos e o e-mail, a agenda ou as páginas que ele pôde ler).

O que você liga no servidor (e-mail, agenda, outros serviços, Telegram ou WhatsApp) recebe o que os seus bots enviam para lá.

## Serviços do Google e outros no celular

- **Relógio.** Celular e relógio conversam pelos Serviços do Google Play, que os pareiam: o convite para entrar, o texto dos avisos e das chamadas que tocam, e o que você responde.
- **Atualizações.** O app da loja é atualizado pelo Google Play.
- **Avisos.** Se você ligar, eles chegam pelo app de avisos que você escolher (UnifiedPush), cifrados pelo seu servidor para este celular.
- **Android Auto e botão do assistente.** Se usar, o que você fala vai para o seu servidor, como acima. Como assistente do celular, o app não lê a sua tela.

## Permissões

Câmera (códigos, fotos, câmera da ligação), microfone (voz e ligações), localização aproximada e exata (só como acima), avisos, alarmes exatos (alarmes que você pede a um bot), ligações e aviso em tela cheia (um bot ligando para você), biometria (trava do app, conferida pelo celular). Cada uma é pedida quando é usada pela primeira vez e pode ser recusada.

## O sinal diário de um servidor

Um servidor pode avisar, uma vez por dia, que existe, sem dizer de quem é: a versão, o sistema e se é a primeira vez do dia, da semana, do mês ou de todas. Hoje não há endereço que o receba, então nada é enviado. Como desligar: [mapa de uso](../mapa-de-uso.md). O app não envia sinal desse tipo.

## Denunciar uma resposta

No menu de uma resposta, **Denunciar resposta** envia a resposta, o motivo que você escolheu, o que você escreveu e o seu nome a quem cuida do seu servidor. Quando o projeto tiver o endereço que as recebe (hoje não há, e nada é enviado), o motivo e o que você escrever chegam também a quem faz o anarchy, sem o seu nome nem nada que identifique você ou o servidor; a resposta do bot vai junto só se você ligar essa opção na janela. O que vai e como desligar: [denúncias](../denuncias.md).

## Por quanto tempo fica, e como apagar a sua conta

O que está no servidor fica até alguém do servidor remover.

**No app:** Configurações → **Apagar a conta** (para todos menos quem cuida do servidor). O mesmo está nas configurações da página web do seu servidor.

**Sem o app:** abra o seu servidor num navegador e use as configurações, ou peça a quem cuida dele para remover você (**Pessoas**).

Antes de apagar, **Baixar meus dados** entrega um arquivo com o que é seu, que abre sem o programa. A conta é apagada 7 dias depois do pedido; até lá você só lê, as suas rotinas e automações ficam paradas e dá para voltar atrás. Somem os seus aparelhos, avisos, agendas, e-mail e serviços ligados, senhas, cartão, conversas só suas, memória, arquivos e fotos. O que você disse em conversas com outras pessoas fica, sem o seu nome, e as pastas que dividiu passam a quem cuida do servidor. Uma cópia de segurança antiga guarda os dados até ela mesma sair; ao voltar a uma cópia, o que foi apagado é apagado de novo.

O registro de quem entrou (aparelho, se foi em casa ou de fora, e o que foi recusado) fica 90 dias. Nenhum endereço de rede é guardado nele.

Quem cuida de um servidor apaga tudo apagando a pasta de dados dele.

## Crianças

O anarchy não é voltado a crianças.

## Contato

A [página de problemas](https://github.com/projectanarchybot/anarchybot/issues) do projeto (pública: não escreva nada privado nela). Sobre o que fica num servidor, fale com quem cuida dele.
