/**
 * What it takes to register a service of the store: the words of its steps, loaded only where they
 * are shown, and what each step has to be copied to the other side.
 */
import { tongueOf } from '../lib/tongue'
import table from '../../../crates/core/src/services.json' with { type: 'json' }
import { t } from '../lib/texts'
import type { Registrable } from '../lib/protocol'
import type words from '../lib/words/pages/registrations-pt'

export type Copy = 'redirect' | 'manifest' | 'origin' | 'create' | 'grant'
/** One thing to do, at `link`, with what is to be copied there. */
export type Step = { text: string; link?: string; copy?: Copy }
/** What each step says, in the order of its places. */
export type Guides = Record<Registrable, string[]>
export type RegistrationWords = typeof words

export const FIELDS: Record<Registrable, (keyof RegistrationWords['fields'])[]> = {
  google: ['clientId', 'clientSecret'],
  github: ['clientId', 'clientSecret'],
  slack: ['clientId', 'clientSecret'],
  slackChat: ['botToken', 'appToken'],
  discord: ['botToken'],
  onepassword: ['token'],
  bitwarden: ['clientId', 'clientSecret', 'password'],
  protonpass: ['token'],
}

export const isVault = (provider: Registrable): boolean => provider === 'onepassword' || provider === 'bitwarden' || provider === 'protonpass'

/** Where each step is done and what is copied there, in the order the words tell them. */
const PLACES: Record<Registrable, Omit<Step, 'text'>[]> = {
  google: [
    { link: 'https://console.cloud.google.com/projectcreate' },
    { link: 'https://console.cloud.google.com/flows/enableapi?apiid=gmail.googleapis.com,caldav.googleapis.com,calendar-json.googleapis.com,drive.googleapis.com,docs.googleapis.com,sheets.googleapis.com,slides.googleapis.com' },
    { link: 'https://console.cloud.google.com/flows/enableapi?apiid=gmailmcp.googleapis.com,drivemcp.googleapis.com,docsmcp.googleapis.com,sheetsmcp.googleapis.com,slidesmcp.googleapis.com' },
    { link: 'https://console.cloud.google.com/auth/overview' },
    {},
    { link: 'https://console.cloud.google.com/auth/clients/create', copy: 'redirect' },
    {},
  ],
  github: [
    { link: 'https://github.com/settings/applications/new', copy: 'origin' },
    { copy: 'redirect' },
    {},
  ],
  slack: [
    { link: 'https://api.slack.com/apps', copy: 'manifest' },
    {},
    {},
    {},
  ],
  slackChat: [
    { link: 'https://api.slack.com/apps', copy: 'manifest' },
    {},
    {},
  ],
  discord: [
    { link: 'https://discord.com/developers/applications' },
    {},
    {},
  ],
  onepassword: [
    {},
    { link: 'https://developer.1password.com/docs/service-accounts/get-started/' },
    { link: 'https://developer.1password.com/docs/cli/get-started/' },
  ],
  bitwarden: [
    { link: 'https://vault.bitwarden.com' },
    { link: 'https://bitwarden.com/help/personal-api-key/' },
    { link: 'https://bitwarden.com/help/cli/' },
  ],
  protonpass: [
    {},
    { link: 'https://protonpass.github.io/pass-cli/get-started/installation/' },
    { copy: 'create' },
    { copy: 'grant' },
  ],
}

export const stepsOf = (words: RegistrationWords, provider: Registrable): Step[] => PLACES[provider].map((place, at) => ({ ...place, text: words.guides[provider][at]! }))

let loading: Promise<RegistrationWords> | undefined

export function registrationWords(): Promise<RegistrationWords> {
  return (loading ??= {
    pt: () => import('../lib/words/pages/registrations-pt'),
    en: () => import('../lib/words/pages/registrations-en'),
    es: () => import('../lib/words/pages/registrations-es'),
  }
    [tongueOf(t.language)]()
    .then((found) => found.default))
}

/** The same scopes the server asks for, so that the app made by the manifest allows them. */
const slackScopes = table.services.find((one) => one.key === 'slack')?.scopes?.split(' ') ?? []

const manifest = (name: string, rest: object): string => JSON.stringify({ display_information: { name }, ...rest })

/** What a step has to be copied: an address of this server, a manifest or a command. */
export function copied(provider: Registrable, copy: Copy, origin: string, vaultName: string): string {
  const redirect = `${origin}/oauth/return`
  if (copy === 'redirect') return redirect
  if (copy === 'origin') return origin
  if (copy === 'create') return 'pass-cli pat create --name anarchy --expiration 1y'
  if (copy === 'grant') return `pass-cli pat access grant --personal-access-token-name anarchy --vault-name ${vaultName} --role viewer`
  if (provider === 'slack') return manifest('anarchy', { oauth_config: { redirect_urls: [redirect], scopes: { user: slackScopes } } })
  return manifest('anarchy', {
    features: { app_home: { messages_tab_enabled: true, messages_tab_read_only_enabled: false }, bot_user: { display_name: 'anarchy', always_online: true } },
    oauth_config: { scopes: { bot: ['app_mentions:read', 'chat:write', 'files:read', 'files:write', 'im:history'] } },
    settings: { event_subscriptions: { bot_events: ['app_mention', 'message.im'] }, interactivity: { is_enabled: true }, socket_mode_enabled: true },
  })
}
