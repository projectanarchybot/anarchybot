<script lang="ts">
  import { untrack } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { latest } from '../lib/latest.svelte'
  import { t } from '../lib/page-texts'
  import type { CalendarEvent } from '../lib/protocol'
  import Alert from '../ui/Alert.svelte'
  import Dialog from '../ui/Dialog.svelte'
  import Field from '../ui/Field.svelte'

  type Props = { event: CalendarEvent; onclose: () => void }
  let { event, onclose }: Props = $props()

  const app = useApp()
  const sending = new Asking()

  let typed = $state(untrack(() => event.guests?.map((one) => one.address).join(', ') ?? ''))
  /** The invitation leaves from the first account. */
  const accounts = latest(() => () => app.ask({ type: 'mailAccounts' }))
  const from = $derived(accounts.value?.[0]?.address)
  const guests = $derived(typed.split(/[,;\s]+/).filter(Boolean))

  async function send() {
    if (guests.length > 0 && (await sending.run(() => app.ask({ type: 'inviteToEvent', id: event.id, guests })))) onclose()
  }
</script>

<!-- Sending is the yes of the person: the window says what goes and from where. -->
<Dialog title={t.agendaPage.invite} submitLabel={from === undefined ? undefined : t.agendaPage.send} busy={sending.busy} dimmed {onclose} onsubmit={() => void send()}>
  <div class="flex flex-col gap-4">
    {#if sending.failure || accounts.failure}<Alert>{sending.failure ?? accounts.failure}</Alert>{/if}
    <Field label={t.agendaPage.guests} help={t.agendaPage.guestsHint}>
      {#snippet children(field)}
        <input class="control h-12 max-mid:text-16" inputmode="email" autocapitalize="off" {...field} bind:value={typed} />
      {/snippet}
    </Field>
    {#if from !== undefined}
      <p class="text-13 text-muted">{t.agendaPage.inviteText(from)}</p>
    {:else if accounts.value}
      <p class="text-13 text-muted">{t.agendaPage.inviteNoMail}</p>
    {/if}
  </div>
</Dialog>
