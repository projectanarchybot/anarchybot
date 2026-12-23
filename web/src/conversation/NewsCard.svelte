<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { daysBetween } from '../lib/format'
  import { safeHref } from '../lib/markdown'
  import { longDay, priceOf } from '../lib/page-format'
  import { t } from '../lib/page-texts'
  import type { Agent, News } from '../lib/protocol'
  import { planOf } from '../routines/plan'
  import Alert from '../ui/Alert.svelte'
  import Bot from '../ui/Bot.svelte'
  import Button from '../ui/Button.svelte'

  type Props = { news: News; agent: Agent }
  let { news, agent }: Props = $props()

  const app = useApp()
  const stopping = new Asking()
  let stopped = $state(false)

  const what = $derived(news.watch.subject ?? news.name)
  const title = $derived.by(() => {
    const { before, after } = news
    if (!after) return t.watches.changed(what)
    const price = priceOf(after)
    if (!before || before.currency !== after.currency) return t.watches.nowAt(what, price)
    return after.cents < before.cents ? t.watches.fell(what, price) : t.watches.rose(what, price)
  })

  function dayBefore(at: number): string {
    const days = daysBetween(at, Date.now())
    if (days === 0) return t.today
    return days === 1 ? t.yesterday : t.watches.onDay(longDay(at))
  }

  const note = $derived([news.before && t.watches.was(priceOf(news.before), dayBefore(news.beforeAt)), news.watch.detail].filter(Boolean).join('. '))
  // An address may be written without its scheme, as it was watched.
  const page = $derived(safeHref(/^https?:\/\//i.test(news.address) ? news.address : `https://${news.address}`))

  async function stop() {
    await stopping.run(async () => {
      const routine = (await app.ask({ type: 'routines' })).list.find((one) => one.id === news.routineId)
      if (routine?.on) await app.ask({ type: 'putRoutine', routine: { ...planOf(routine), on: false } })
      stopped = true
    })
  }
</script>

<div class="flex flex-col gap-3.5 rounded-3xl border border-line bg-panel p-5">
  <div class="flex items-center gap-3">
    <Bot {agent} size={36} state="done" still />
    <p class="flex min-w-0 flex-col">
      <strong class="text-16 leading-[22px] font-semibold">{title}</strong>
      {#if note}<span class="text-13 text-muted">{note}</span>{/if}
    </p>
  </div>
  {#if stopping.failure}<Alert>{stopping.failure}</Alert>{/if}
  <div class="flex gap-2">
    {#if app.participates}
      <Button class="h-11 flex-1 px-4" inert={stopped} onclick={() => void stop()}>{stopped ? t.watches.stopped : t.watches.stop}</Button>
    {/if}
    {#if page}
      <a class="flex h-11 flex-1 items-center justify-center rounded-full bg-strong px-4 font-medium text-on-strong" href={page} target="_blank" rel="noopener noreferrer">
        {t.watches.see}
      </a>
    {/if}
  </div>
</div>
