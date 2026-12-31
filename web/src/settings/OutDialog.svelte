<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { now } from '../lib/clock.svelte'
  import { dateOf } from '../lib/page-format'
  import { t } from '../lib/page-texts'
  import Alert from '../ui/Alert.svelte'
  import Dialog from '../ui/Dialog.svelte'
  import Field from '../ui/Field.svelte'
  import Select from '../ui/Select.svelte'
  import SwitchLine from '../ui/SwitchLine.svelte'

  /** Until when, who answers the requests meanwhile and whether routines go on. */
  type Props = { helpers: string[]; onclose: () => void }
  let { helpers, onclose }: Props = $props()

  const app = useApp()
  const asking = new Asking()
  const tomorrow = dateOf(new Date(now()).setDate(new Date(now()).getDate() + 1))
  let back = $state(tomorrow)
  let delegate = $state('')
  let routines = $state(true)
  let past = $state(false)

  async function start() {
    past = !back || back < tomorrow
    if (past) return
    // The day of the return begins here, where the person is.
    const until = new Date(`${back}T00:00`).getTime()
    const done = await asking.run(() => app.ask({ type: 'goAway', until, delegate: delegate || undefined, routines }))
    if (done) onclose()
  }
</script>

<Dialog title={t.outOfOffice.title} submitLabel={t.outOfOffice.start} busy={asking.busy} {onclose} onsubmit={() => void start()} width={420}>
  <div class="flex flex-col gap-4">
    <Field label={t.outOfOffice.until} error={past ? t.outOfOffice.pastDay : undefined}>
      {#snippet children(field)}
        <input type="date" class="control h-12 max-mid:text-16" min={tomorrow} {...field} bind:value={back} />
      {/snippet}
    </Field>
    {#if helpers.length > 0}
      <Field label={t.outOfOffice.delegate} help={t.outOfOffice.delegateHelp} helpBelow>
        {#snippet children(field)}
          <Select value={delegate} onchoose={(value) => (delegate = value)} {...field}>
            <option value="">{t.outOfOffice.noDelegate}</option>
            {#each helpers as id (id)}<option value={id}>{app.otherPerson(id) ?? t.you}</option>{/each}
          </Select>
        {/snippet}
      </Field>
    {/if}
    <SwitchLine name={t.outOfOffice.routines} help={t.outOfOffice.routinesHelp} get={() => routines} set={(on) => (routines = on)} />
    {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
  </div>
</Dialog>
