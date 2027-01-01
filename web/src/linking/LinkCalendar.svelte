<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { t } from '../lib/page-texts'
  import type { Calendar } from '../lib/protocol'
  import { AGENDA, APPS } from '../lib/route'
  import Input from './Input.svelte'
  import LinkPage from './LinkPage.svelte'
  import PasswordHelp from './PasswordHelp.svelte'

  type Props = { calendars: Calendar[]; onlinked: () => void }
  let { calendars, onlinked }: Props = $props()

  const app = useApp()
  const linking = new Asking()

  let byLink = $state(false)
  /** A calendar only read, by the link it gives: of the advanced mode alone. */
  const linkOnly = $derived(app.advanced && byLink)
  let address = $state('')
  let user = $state('')
  let password = $state('')

  async function link() {
    const calendar = linkOnly ? { kind: 'ics' as const, address } : { kind: 'caldav' as const, address: '', user, password }
    const linked = await linking.run(() => app.ask({ type: 'addCalendar', calendar }))
    if (!linked) return
    onlinked()
    location.hash = AGENDA
  }
</script>

<LinkPage
  app="agenda"
  title={t.linking.calendarTitle}
  note={t.linking.calendarNote}
  linked={calendars.map((one) => ({ id: one.id, name: one.name, detail: one.account ?? (one.kind === 'ics' ? t.linking.byLink : ''), error: one.error }))}
  busy={linking.busy}
  failure={linking.failure && (linking.reason === 'missing' ? t.linking.calendarNotFound : t.linking.failed)}
  stuck={linking.reason === 'missing' ? t.linking.calendarHelp : undefined}
  back={calendars.length > 0 ? AGENDA : APPS}
  otherLabel={app.advanced ? t.linking.byLink : undefined}
  bind:other={byLink}
  onlink={() => void link()}
  onunlink={(id) => void linking.run(() => app.ask({ type: 'removeCalendar', id }))}
  onretry={() => void linking.run(() => app.ask({ type: 'refreshCalendars' }))}
>
  {#if linkOnly}
    <Input label={t.linking.address} bind:value={address} type="url" required help={t.linking.addressHelp} />
  {:else}
    <Input label={t.linking.user} bind:value={user} autocomplete="username" required />
    <Input label={t.linking.password} bind:value={password} type="password" autocomplete="off" required help={t.linking.passwordHelp} />
    <PasswordHelp />
  {/if}
</LinkPage>
