<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { now } from '../lib/clock.svelte'
  import { daysBetween } from '../lib/format'
  import { t } from '../lib/page-texts'
  import type { Agent, Home } from '../lib/protocol'
  import Alert from '../ui/Alert.svelte'
  import Bot from '../ui/Bot.svelte'
  import Button from '../ui/Button.svelte'
  import WaitingCard from '../ui/WaitingCard.svelte'

  /** Whether to keep the routines on, asked by the main bot after nobody came for long. */
  type Props = { agent: Agent; away: NonNullable<Home['away']>; first: boolean }
  let { agent, away, first }: Props = $props()

  const app = useApp()
  const answering = new Asking()
  const id = $props.id()
  const inDays = $derived(-daysBetween(away.pausesAt, now()))

  const answer = (keep: boolean) => void answering.run(() => app.ask({ type: 'keepRoutines', keep }))
</script>

<WaitingCard labelledby={id} {first}>
  <div class="flex items-center gap-3">
    <Bot {agent} size={44} state="waiting" />
    <div class="min-w-0 flex-1">
      <h2 class="text-16 font-semibold" {id}>{t.homePage.away.title}</h2>
      <p class="text-13 font-medium text-orange-ink">{t.homePage.away.since(away.days)}</p>
    </div>
  </div>
  <p class="text-15">{t.homePage.away.text(away.routines, inDays)}</p>
  {#if answering.failure}<Alert>{answering.failure}</Alert>{/if}
  <div class="flex gap-2">
    <Button class="h-11 flex-1 max-mid:h-12" data-safe aria-busy={answering.busy} onclick={() => answer(false)}>{t.homePage.away.pause}</Button>
    <Button look="strong" class="h-11 flex-1 max-mid:h-12" aria-busy={answering.busy} onclick={() => answer(true)}>{t.homePage.away.keep}</Button>
  </div>
</WaitingCard>
