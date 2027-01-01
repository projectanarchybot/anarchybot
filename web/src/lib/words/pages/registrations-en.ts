import type { Guides, RegistrationWords } from '../../../shop/registration'

const guides: Guides = {
  slackChat: [
    'In Slack API, choose “Create New App”, “From a manifest”, your workspace, and paste this manifest.',
    'Install the app (“Install App”) and copy the “Bot User OAuth Token”, which starts with xoxb-.',
    'Under “Basic Information”, “App-Level Tokens”, generate a token with the connections:write permission. It starts with xapp-.',
  ],
  discord: [
    'In the Discord developer portal, create an app (“New Application”).',
    'Under “Bot”, generate the token (“Reset Token”) and paste it here. No privileged permission is needed.',
    'Under “OAuth2”, “URL Generator”, tick the bot scope and the permissions View Channels, Send Messages, Create Public Threads, Send Messages in Threads, Attach Files and Read Message History. Open the address it makes and add the bot to your server.',
  ],
  onepassword: [
    'In 1Password, create a vault only for the bots and put the logins in it, each with the address of its site.',
    'Create a service account that only reads that vault and copy its token.',
  ],
  bitwarden: [
    'In Bitwarden, create a free organization and a collection only for the bots, and put the logins in it with the address of the site.',
    'Under Settings, Security, Keys, view your API key: client_id and client_secret.',
    'Paste below the client_id, the client_secret and your master password.',
  ],
  protonpass: [
    'In Proton Pass, make a vault only for the bots and put there the logins with the address of the site. Access for programs is of the paid plans.',
    'Write the name of that vault, save and sign in to your account on Proton’s page. The access, read-only and good for a year, is created automatically.',
  ],
}

const words: RegistrationWords = {
  missing: 'Registration missing',
  ofHouse: 'Whoever runs the house has to register it first.',
  steps: 'The registration, step by step',
  open: 'Open',
  enterProton: 'Sign in to Proton',
  protonWaits: 'Sign in on Proton’s page. The vault is then connected automatically.',
  preparing: 'Getting the program of the vault ready.',
  copyManifest: 'Copy the manifest',
  fields: {
    vaultName: 'Name of the vault of the bots',
    extraPassword: 'Extra password of Pass (only if you made one)',
    clientId: 'Client ID',
    clientSecret: 'Client secret',
    botToken: 'Bot token',
    appToken: 'App token (starts with xapp-)',
    token: 'Access token',
    password: 'Master password',
  },
  done: (shown: string) => `Registered: ${shown}`,
  holds: (items: string) => (items === '1' ? '1 item in the vault' : `${items} items in the vault`),
  forget: 'Delete the registration',
  forgetTitle: 'Delete the registration?',
  forgetText: (name: string) => `What was typed is forgotten, and whatever depended on it stops until ${name} is registered again.`,
  whose: 'Whose vault',
  mine: 'Only mine',
  house: 'The whole house',
  bots: 'Who may use the vault',
  vaultNote: 'A password leaves the vault only to fill in a page of the site the item names. The bots never see it.',
  chatNote: 'Requests show up in the chat, with buttons. Only the answer of someone you tied counts.',
  guides,
}

export default words
