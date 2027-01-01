<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { later } from '../lib/lazy'
  import { t } from '../lib/page-texts'
  import type { MailAccount } from '../lib/protocol'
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

  let editing = $state<string>()
  const edited = $derived(accounts.find((one) => one.id === editing))
  let address = $state('')
  let password = $state('')

  function linkedNow(): void {
    onlinked()
    location.hash = EMAIL
  }

  async function link() {
    const linked = await linking.run(() => app.ask({ type: 'addMailAccount', account: { address: address.trim(), password } }))
    if (linked) linkedNow()
  }
</script>

<LinkPage
  app="email"
  title={t.linking.mailTitle}
  note={t.linking.mailNote}
  linked={accounts.map((one) => ({ id: one.id, name: one.name, detail: one.address, error: one.error }))}
  busy={linking.busy}
  failure={linking.failure && (linking.reason === 'missing' ? t.linking.mailNotFound : t.linking.failed)}
  stuck={linking.reason === 'missing' ? t.linking.mailHelp : undefined}
  back={accounts.length > 0 ? EMAIL : APPS}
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
  <PasswordHelp />
</LinkPage>

{#if edited}
  {#await identity() then { default: MailIdentity }}<MailIdentity account={edited} onclose={() => (editing = undefined)} />{/await}
{/if}
