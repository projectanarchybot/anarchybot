/**
 * What it takes to register, in the house, a service of the store: the words of its steps, loaded only
 * where they are shown, and what is copied to the other side.
 */
import { tongueOf } from '../lib/tongue'
import { t } from '../lib/texts'
import type { Registrable } from '../lib/protocol'
import type words from '../lib/words/pages/registrations-pt'

/** Opened by our one registration alone: where we have none yet, nobody is asked to make one. */
export type ByUs = 'google' | 'github' | 'slack'
export type Guided = Exclude<Registrable, ByUs>
/** One thing to do, at `link`, with the manifest to be copied there. */
export type Step = { text: string; link?: string; copy?: true }
/** What each step says, in the order of its places. */
export type Guides = Record<Guided, string[]>
export type RegistrationWords = typeof words

export const FIELDS: Record<Guided, (keyof RegistrationWords['fields'])[]> = {
  slackChat: ['botToken', 'appToken'],
  discord: ['botToken'],
  onepassword: ['token'],
  bitwarden: ['clientId', 'clientSecret', 'password'],
  protonpass: ['vaultName', 'extraPassword'],
}

const BY_US: Record<ByUs, true> = { google: true, github: true, slack: true }
export const guided = (provider: Registrable): provider is Guided => !(provider in BY_US)

export const isVault = (provider: Registrable): boolean => provider === 'onepassword' || provider === 'bitwarden' || provider === 'protonpass'

/** Where each step is done and what is copied there, in the order the words tell them. */
const PLACES: Record<Guided, Omit<Step, 'text'>[]> = {
  slackChat: [
    { link: 'https://api.slack.com/apps', copy: true },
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
  ],
  bitwarden: [
    { link: 'https://vault.bitwarden.com' },
    { link: 'https://bitwarden.com/help/personal-api-key/' },
    {},
  ],
  protonpass: [
    {},
    {},
  ],
}

export const stepsOf = (words: RegistrationWords, provider: Guided): Step[] => PLACES[provider].map((place, at) => ({ ...place, text: words.guides[provider][at]! }))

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

/** What the app of the bot of Slack is made with. */
export const SLACK_CHAT_MANIFEST = JSON.stringify({
  display_information: { name: 'anarchy' },
  features: { app_home: { messages_tab_enabled: true, messages_tab_read_only_enabled: false }, bot_user: { display_name: 'anarchy', always_online: true } },
  oauth_config: { scopes: { bot: ['app_mentions:read', 'chat:write', 'files:read', 'files:write', 'im:history'] } },
  settings: { event_subscriptions: { bot_events: ['app_mention', 'message.im'] }, interactivity: { is_enabled: true }, socket_mode_enabled: true },
})
