<script module lang="ts">
  import { lazy } from '../lib/lazy'

  const dialog = lazy(() => import('./OutDialog.svelte'))
</script>

<script lang="ts">
  import { narrow, useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { watchAway } from '../lib/away.svelte'
  import { roughNow } from '../lib/clock.svelte'
  import { day } from '../lib/format'
  import { t } from '../lib/page-texts'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import ItemRow from './ItemRow.svelte'
  import RowsCard from './RowsCard.svelte'

  /** "Ausência", by the card of who one is. */
  const app = useApp()
  const asking = new Asking()
  const away = watchAway(app)
  const mine = $derived(away.now?.mine)
  const out = $derived(mine !== undefined && mine.until > roughNow())
  let choosing = $state(false)

  /** Who may answer changes with who comes in, and with what each one chose, of which nothing is told here. */
  async function choose() {
    await away.again()
    choosing = true
  }

  const line = $derived.by(() => {
    if (!mine || !out) return narrow.current ? t.outOfOffice.lineShort : t.outOfOffice.line
    const who = mine.delegate === undefined ? t.outOfOffice.nobodyAnswers : mine.accepted ? t.outOfOffice.answers(app.otherPerson(mine.delegate) ?? t.you) : t.outOfOffice.waitingYes(app.otherPerson(mine.delegate) ?? t.you)
    // No full stop between the two: the date may end in one.
    return `${t.outOfOffice.away(day.format(mine.until))} · ${who}`
  })
</script>

<RowsCard name="ausente" label={t.outOfOffice.title}>
  <ItemRow title={t.outOfOffice.title} detail={line} wrap wholeTitle below={asking.failure ? failed : undefined}>
    {#snippet end()}
      {#if out}
        <Button class="h-11 flex-none px-4" aria-busy={asking.busy} onclick={() => void asking.run(() => app.ask({ type: 'comeBack' }))}>{t.outOfOffice.back}</Button>
      {:else}
        <Button class="h-11 flex-none px-4" inert={!away.now} onclick={() => void choose()}>{t.outOfOffice.set}</Button>
      {/if}
    {/snippet}
  </ItemRow>
</RowsCard>

{#snippet failed()}
  <Alert>{asking.failure}</Alert>
{/snippet}

{#if choosing && away.now}
  {#await dialog() then { default: OutDialog }}<OutDialog helpers={away.now!.helpers} onclose={() => (choosing = false)} />{/await}
{/if}
