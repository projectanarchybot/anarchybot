<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { later } from '../lib/lazy'
  import { t } from '../lib/page-texts'
  import type { MailAccount, MailServer, NewMailAccount } from '../lib/protocol'
  import { APPS, EMAIL, LINK_ID, mailHref } from '../lib/route'
  import EnterWith from './EnterWith.svelte'
  import Input from './Input.svelte'
  import LinkPage from './LinkPage.svelte'
  import PasswordHelp from './PasswordHelp.svelte'

  type Props = { accounts: MailAccount[]; onlinked: () => void }
  let { accounts, onlinked }: Props = $props()

  const app = useApp()
  const linking = new Asking()

  const identity = later(() => import('./MailIdentity.svelte'))

  let other = $state(false)
  let editing = $state<string>()
  const edited = $derived(accounts.find((one) => one.id === editing))
  let address = $state('')
  let password = $state('')
  let imapHost = $state('')
  let imapPort = $state('993')
  let smtpHost = $state('')
  let smtpPort = $state('465')

  const server = (host: string, port: string): MailServer => ({ host: host.trim(), port: Number(port) })

  function linkedNow(): void {
    onlinked()
    location.hash = EMAIL
  }

  async function link() {
    const servers = other ? { imap: server(imapHost, imapPort), smtp: server(smtpHost, smtpPort) } : {}
    const account: NewMailAccount = { address: address.trim(), password, ...servers }
    const linked = await linking.run(() => app.ask({ type: 'addMailAccount', account }))
    if (linked) linkedNow()
  }
</script>

<LinkPage
  app="email"
  title={t.linking.mailTitle}
  note={t.linking.mailNote}
  linked={accounts.map((one) => ({ id: one.id, name: one.name, detail: one.address, error: one.error }))}
  busy={linking.busy}
  failure={linking.failure && t.linking.failed}
  back={accounts.length > 0 ? EMAIL : APPS}
  bind:other
  onlink={() => void link()}
  onunlink={(id) => void linking.run(() => app.ask({ type: 'removeMailAccount', id }))}
  onedit={{ label: t.linking.identity, chosen: (id) => (editing = id) }}
  onretry={() => void linking.run(() => app.ask({ type: 'refreshMail' }))}
>
  <EnterWith
    ways={[
      { provider: 'google', service: 'google-gmail' },
      { provider: 'microsoft', service: 'microsoft-mail' },
    ]}
    linked={accounts}
    here={mailHref(LINK_ID)}
    onentered={linkedNow}
  />
  <Input label={t.linking.mail} bind:value={address} type="email" autocomplete="email" required />
  <Input label={t.linking.password} bind:value={password} type="password" autocomplete="off" required help={t.linking.passwordHelp} />
  {#if other}
    {#snippet serverFields(group: string, host: string, port: string, set: (host: string, port: string) => void)}
      <fieldset class="flex gap-3">
        <legend class="mb-2 font-semibold">{group}</legend>
        <div class="min-w-0 flex-1"><Input label={t.linking.host} bind:value={() => host, (next) => set(next, port)} required /></div>
        <div class="w-24 flex-none"><Input label={t.linking.port} bind:value={() => port, (next) => set(host, next)} inputmode="numeric" required /></div>
      </fieldset>
    {/snippet}
    {@render serverFields(t.linking.reading, imapHost, imapPort, (host, port) => ([imapHost, imapPort] = [host, port]))}
    {@render serverFields(t.linking.sending, smtpHost, smtpPort, (host, port) => ([smtpHost, smtpPort] = [host, port]))}
  {/if}
  <PasswordHelp />
</LinkPage>

{#if edited}
  {#await identity() then { default: MailIdentity }}<MailIdentity account={edited} onclose={() => (editing = undefined)} />{/await}
{/if}
