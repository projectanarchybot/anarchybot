<script lang="ts">
  import { narrow, useApp } from '../lib/app.svelte'
  import { now } from '../lib/clock.svelte'
  import { monthTitle, plain, usd } from '../lib/format'
  import { latest } from '../lib/latest.svelte'
  import type { Workspace } from '../lib/protocol'
  import { MORE } from '../lib/route'
  import { t } from '../lib/texts'
  import Tabs from '../Tabs.svelte'
  import Alert from '../ui/Alert.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import Meter from '../ui/Meter.svelte'
  import Select from '../ui/Select.svelte'
  import Spinner from '../ui/Spinner.svelte'
  import AgentList from './AgentList.svelte'
  import AgentTable from './AgentTable.svelte'
  import DayChart from './DayChart.svelte'
  import { forecast, monthBack, monthKey, offsetIn } from './month'
  import { rows } from './rows'

  type Props = { workspace: Workspace }
  let { workspace }: Props = $props()

  /** How far back the phone lets the month be chosen from its list. */
  const LISTED = 12

  const app = useApp()

  /** Months before this one. */
  let back = $state(0)
  const thisMonth = $derived(monthBack(now(), 0).getTime())
  const first = $derived(monthBack(thisMonth, back))
  const today = $derived(back === 0 ? new Date(now()).getDate() : undefined)
  // Asked again when something more was spent.
  const spent = $derived(workspace.spend?.usedUsd)

  const asked = latest(() => {
    const month = first
    void spent
    return () => app.ask({ type: 'usage', month: monthKey(month), offset: offsetIn(month) }).then((usage) => ({ ...usage, month }))
  })
  const usage = $derived(asked.value)
  const lines = $derived(rows(usage?.agents ?? [], (id) => app.agent(id)))
  const ahead = $derived(
    usage && today !== undefined ? forecast(usage.spentUsd, today, usage.days.length) : undefined,
  )
  const shownToday = $derived(usage?.month.getTime() === thisMonth ? new Date(now()).getDate() : undefined)
  const limit = $derived(usage?.limitUsd)

  const months = $derived(Array.from({ length: LISTED }, (_, index) => ({ back: index, title: monthTitle(monthBack(thisMonth, index), now()) })))
</script>

{#snippet amount(total: number, estimated: boolean | undefined, limitUsd: number | undefined)}
  <p class="flex flex-wrap items-baseline gap-x-2 text-34 font-semibold tabular-nums">
    {usd(total, estimated)}
    {#if limitUsd !== undefined}<span class="text-13 font-normal tracking-normal text-muted">{t.outOf(plain(limitUsd))}</span>{/if}
  </p>
{/snippet}

<div class="flex min-h-0 min-w-0 flex-1 flex-col max-mid:h-full">
  <main class="flex min-h-0 flex-1 flex-col mid:overflow-hidden mid:rounded-[24px] mid:surface">
    <header class="flex flex-none items-center gap-2 px-7 py-6 max-mid:px-4 max-mid:py-3">
      {#if narrow.current}<IconButton icon="chevronLeft" label={t.back} size={44} iconSize={22} href={MORE} />{/if}
      <h1 class="min-w-0 flex-1 text-28 font-semibold max-mid:text-22">{t.usage}</h1>
      {#if narrow.current}
        <Select look="chip" aria-label={t.usagePage.month} value={String(back)} onchoose={(chosen) => (back = Number(chosen))}>
          {#each months as month (month.back)}<option value={String(month.back)}>{month.title}</option>{/each}
        </Select>
      {:else}
        <IconButton icon="chevronLeft" label={t.usagePage.previous} look="outline" onclick={() => back++} />
        <p class="min-w-28 text-center text-16 font-semibold" role="status">{monthTitle(first, now())}</p>
        <IconButton icon="chevronRight" label={t.usagePage.next} look="outline" disabled={back === 0} onclick={() => back--} />
      {/if}
    </header>

    <div class="flex min-h-0 flex-1 flex-col gap-3.5 overflow-y-auto px-7 pb-7 max-mid:gap-3 max-mid:px-4 max-mid:pb-2">
      {#if asked.failure}<Alert>{asked.failure}</Alert>{/if}
      {#if !usage}
        {#if !asked.failure}<Spinner label={t.usagePage.loading} />{/if}
      {:else if narrow.current}
        <section class="card flex-none rounded-3xl!">
          <h2 class="text-13 text-muted">{t.usagePage.spent}</h2>
          {@render amount(usage.spentUsd, usage.estimated, limit)}
          <DayChart
            days={usage.days}
            first={usage.month}
            today={shownToday}
            estimated={usage.estimated}
            note={ahead === undefined ? '' : t.usagePage.pace(usd(ahead, usage.estimated))}
          />
        </section>
        <section class="card flex-none rounded-3xl!">
          {#if lines.length > 0}<AgentList rows={lines} />{:else}<p class="text-muted">{t.usagePage.nothing}</p>{/if}
        </section>
      {:else}
        <div class="grid flex-none grid-cols-[repeat(auto-fit,minmax(220px,1fr))] gap-3.5">
          <section class="card">
            <h2 class="text-13 text-muted">{t.usagePage.spent}</h2>
            {@render amount(usage.spentUsd, usage.estimated, limit)}
            {#if limit !== undefined}<Meter value={limit ? usage.spentUsd / limit : 1} bars={27} />{/if}
          </section>
          {#if ahead !== undefined}
            <section class="card">
              <h2 class="text-13 text-muted">{t.usagePage.forecast}</h2>
              {@render amount(ahead, usage.estimated, undefined)}
              {#if limit !== undefined}
                <p class={['text-13', ahead <= limit ? 'text-green-ink' : 'text-red-ink']}>
                  {ahead <= limit ? t.usagePage.within : t.usagePage.beyond}
                </p>
              {/if}
            </section>
          {/if}
          {#if usage.cachedShare !== undefined}
            <section class="card">
              <h2 class="text-13 text-muted">{t.usagePage.reused}</h2>
              <p class="text-34 font-semibold tabular-nums">{Math.round(usage.cachedShare * 100)}%</p>
              <p class="text-13 text-muted">{t.usagePage.reusedNote}</p>
            </section>
          {/if}
        </div>
        <section class="card flex-none">
          <DayChart days={usage.days} first={usage.month} today={shownToday} estimated={usage.estimated} />
        </section>
        <section class="card flex-none overflow-x-auto">
          {#if lines.length > 0}<AgentTable rows={lines} />{:else}<p class="text-muted">{t.usagePage.nothing}</p>{/if}
        </section>
      {/if}
    </div>
  </main>
  {#if narrow.current}<Tabs />{/if}
</div>
