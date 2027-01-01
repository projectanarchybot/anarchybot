<script module lang="ts">
  import { lazy } from '../lib/lazy'

  const dialog = lazy(() => import('./OutDialog.svelte'))
</script>

<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { watchAway } from '../lib/away.svelte'
  import { roughNow } from '../lib/clock.svelte'
  import { day } from '../lib/format'
  import { t } from '../lib/page-texts'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import { marked } from './finding.svelte'

  /** "Estou fora", by the card of who one is. */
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
    if (!mine || !out) return t.outOfOffice.delegateHelp
    const who = mine.delegate === undefined ? t.outOfOffice.nobodyAnswers : mine.accepted ? t.outOfOffice.answers(app.otherPerson(mine.delegate) ?? t.you) : t.outOfOffice.waitingYes(app.otherPerson(mine.delegate) ?? t.you)
    // No full stop between the two: the date may end in one.
    return `${t.outOfOffice.away(day.format(mine.until))} · ${who}`
  })
</script>

<section class="surface flex flex-none items-center gap-3.5 rounded-3xl p-4.5" aria-label={t.outOfOffice.title} tabindex="-1" {@attach marked('ausente')}>
  <IconTile icon="calendarClock" tone="violet" size={56} />
  <div class="flex min-w-0 flex-1 flex-col">
    <h2 class="text-17 font-semibold">{t.outOfOffice.title}</h2>
    <p class="text-13 text-muted">{line}</p>
    {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
  </div>
  {#if out}
    <Button class="h-11 px-4" aria-busy={asking.busy} onclick={() => void asking.run(() => app.ask({ type: 'comeBack' }))}>{t.outOfOffice.back}</Button>
  {:else}
    <Button class="h-11 px-4" inert={!away.now} onclick={() => void choose()}>{t.outOfOffice.start}</Button>
  {/if}
</section>

{#if choosing && away.now}
  {#await dialog() then { default: OutDialog }}<OutDialog helpers={away.now!.helpers} onclose={() => (choosing = false)} />{/await}
{/if}
