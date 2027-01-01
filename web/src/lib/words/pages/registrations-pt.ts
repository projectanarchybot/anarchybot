/**
 * The registrations some services ask for, downloaded only where one is shown. Each step is what to
 * do, where, and what to copy there.
 */
import type { Guides } from '../../../shop/registration'

const guides: Guides = {
  google: [
    'Crie um projeto no console do Google Cloud, com a sua conta.',
    'Ative as APIs do Gmail, da Agenda, do Drive, dos Documentos, das Planilhas e das Apresentações.',
    'Ative também as APIs que o Google faz para assistentes (MCP).',
    'Em Público-alvo, escolha. Só para a sua conta: modo Pessoal, sem revisão e sem aviso (não é possível mudar depois). Para a casa toda: Externo, e depois “Publicar app”.',
    'Gmail e Drive são permissões restritas, e Agenda, Documentos, Planilhas e Apresentações são sensíveis: para liberar a qualquer pessoa, o Google revisa o app. Em casa não precisa: publicado sem revisão, ele mostra um aviso (siga em “Avançado”) e vale para até 100 pessoas. Em modo de teste também não há revisão, mas a entrada vence em 7 dias.',
    'Crie um cliente do tipo Aplicativo da Web, marque “Usar este cliente para um agente com IA” e informe este endereço de retorno. O Google só aceita https ou localhost, nunca um número de IP.',
    'Copie o ID e a chave secreta do cliente e cole aqui embaixo.',
  ],
  github: [
    'Crie um OAuth App nas configurações de desenvolvedor do GitHub. Em “Homepage URL”, informe o endereço deste servidor.',
    'Em “Authorization callback URL”, informe este endereço de retorno.',
    'Registre, gere um “client secret” e cole aqui o Client ID e o secret.',
  ],
  slack: [
    'Em Slack API, escolha “Create New App”, “From a manifest”, o seu espaço de trabalho, e cole este manifesto. O endereço de retorno precisa ser https ou localhost.',
    'Em “Agents & AI Apps”, ative “Model Context Protocol”.',
    'Instale o app no espaço de trabalho (“Install App”). Só apps internos como este, ou da loja do Slack, podem usar essa conexão.',
    'Em “Basic Information”, copie o Client ID e o Client Secret e cole aqui.',
  ],
  slackChat: [
    'Em Slack API, escolha “Create New App”, “From a manifest”, o seu espaço de trabalho, e cole este manifesto.',
    'Instale o app (“Install App”) e copie o “Bot User OAuth Token”, que começa com xoxb-.',
    'Em “Basic Information”, “App-Level Tokens”, gere um token com a permissão connections:write. Ele começa com xapp-.',
  ],
  discord: [
    'No portal de desenvolvedores do Discord, crie um app (“New Application”).',
    'Em “Bot”, gere o token (“Reset Token”) e cole aqui. Não precisa ativar nenhuma permissão privilegiada.',
    'Em “OAuth2”, “URL Generator”, marque o escopo bot e as permissões Ver canais, Enviar mensagens, Criar tópicos públicos, Enviar mensagens em tópicos, Anexar arquivos e Ler o histórico. Abra o endereço gerado e adicione o bot no seu servidor.',
  ],
  onepassword: [
    'No 1Password, crie um cofre só para os bots e adicione nele os logins, cada um com o endereço do site.',
    'Crie uma conta de serviço que só lê esse cofre e copie o token dela.',
  ],
  bitwarden: [
    'No Bitwarden, crie uma organização gratuita e uma coleção só para os bots, e adicione nela os logins com o endereço do site.',
    'Em Configurações, Segurança, Chaves, veja a sua chave de API: client_id e client_secret.',
    'Cole aqui embaixo o client_id, o client_secret e a sua senha mestra.',
  ],
  protonpass: [
    'No Proton Pass, crie um cofre só para os bots e adicione nele os logins com o endereço do site. O acesso para programas é dos planos pagos.',
    'Escreva o nome desse cofre, salve e entre na sua conta na página do Proton. O acesso, só de leitura e válido por um ano, é criado automaticamente.',
  ],
}

export default {
  missing: 'Falta o cadastro',
  ofHouse: 'Quem cuida da casa precisa fazer o cadastro antes.',
  steps: 'O cadastro, passo a passo',
  open: 'Abrir',
  enterProton: 'Entrar no Proton',
  protonWaits: 'Entre na página do Proton. Em seguida, o cofre é conectado automaticamente.',
  preparing: 'Preparando o programa do cofre.',
  copy: { redirect: 'Copiar o endereço de retorno', manifest: 'Copiar o manifesto', origin: 'Copiar o endereço' },
  fields: {
    vaultName: 'Nome do cofre dos bots',
    extraPassword: 'Senha extra do Pass (só se você criou uma)',
    clientId: 'ID do cliente',
    clientSecret: 'Chave secreta do cliente',
    botToken: 'Token do bot',
    appToken: 'Token do app (começa com xapp-)',
    token: 'Token de acesso',
    password: 'Senha mestra',
  },
  done: (shown: string) => `Cadastro feito: ${shown}`,
  holds: (items: string) => (items === '1' ? '1 item no cofre' : `${items} itens no cofre`),
  forget: 'Apagar o cadastro',
  forgetTitle: 'Apagar o cadastro?',
  forgetText: (name: string) => `O que foi digitado é esquecido, e o que dependia disso para de funcionar até cadastrar novamente o ${name}.`,
  whose: 'De quem é o cofre',
  mine: 'Só meu',
  house: 'Da casa toda',
  bots: 'Quem pode usar o cofre',
  vaultNote: 'A senha sai do cofre só na hora de preencher a página do site que o item diz. Os bots nunca a veem.',
  chatNote: 'Os pedidos aparecem na conversa, com botões. Só vale a resposta de quem você conectou.',
  guides,
}
