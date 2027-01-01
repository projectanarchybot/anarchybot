/**
 * The registrations some services ask for, downloaded only where one is shown. Each step is what to
 * do, where, and what to copy there.
 */
import type { Guides } from '../../../shop/registration'

const guides: Guides = {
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
  copyManifest: 'Copiar o manifesto',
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
