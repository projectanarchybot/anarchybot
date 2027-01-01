<script module lang="ts">
  import { later } from '../lib/lazy'

  const peopleUse = later(() => import('./PeopleUse.svelte'))
</script>

<script lang="ts">
  import { narrow, useApp } from '../lib/app.svelte'
  import { now } from '../lib/clock.svelte'
  import { plain, usd } from '../lib/format'
  import { monthTitle } from '../lib/page-format'
  import { latest } from '../lib/latest.svelte'
  import type { MonthUsage, Workspace } from '../lib/protocol'
  import { APPS } from '../lib/route'
  import { t } from '../lib/page-texts'
  import SectionPage from '../SectionPage.svelte'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import Meter from '../ui/Meter.svelte'
  import Select from '../ui/Select.svelte'
  import Spinner from '../ui/Spinner.svelte'
  import AgentList from './AgentList.svelte'
  import AgentTable from './AgentTable.svelte'
  import DayChart from './DayChart.svelte'
  import SourceList from './SourceList.svelte'
  import { forecast, monthBack, monthKey, offsetIn } from './month'
  import { rows } from './rows'
  import { more } from '../ui/moreIcons'

  type Props = { workspace: Workspace }
  let { workspace }: Props = $props()

  /** How far back the phone lets the month be chosen from its list. */
  const LISTED = 12

  const app = useApp()
  const totalOf = (used: number, of: number | undefined) => (of === undefined ? usd(used) : t.usagePage.byPerson.of(usd(used), plain(of)))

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

<!-- Where it came from, and what each person spent and may for who takes care of the people. -->
{#snippet rest(usage: MonthUsage, limit: number | undefined)}
  <SourceList {usage} />
  {#if app.manages}
    {#await peopleUse() then { default: PeopleUse }}
      <PeopleUse title={monthTitle(first, now())} total={totalOf(usage.spentUsd, limit)} rev={spent} />
    {/await}
  {/if}
{/snippet}

{#snippet limits(size: string)}
  {#if app.owns}
    <Button class="px-4.5 {size}" onclick={() => app.showLimits()}>{t.limits.title}</Button>
  {/if}
{/snippet}

{#snippet chooser()}
  {#if narrow.current}
    <Select look="chip" aria-label={t.usagePage.month} value={String(back)} onchoose={(chosen) => (back = Number(chosen))}>
      {#each months as month (month.back)}<option value={String(month.back)}>{month.title}</option>{/each}
    </Select>
  {:else}
    {@render limits('h-11')}
    <IconButton icon="chevronLeft" label={t.usagePage.previous} look="outline" onclick={() => back++} />
    <p class="min-w-28 text-center text-16 font-semibold" role="status">{monthTitle(first, now())}</p>
    <IconButton icon={more.chevronRight} label={t.usagePage.next} look="outline" disabled={back === 0} onclick={() => back--} />
  {/if}
{/snippet}

<SectionPage title={t.usage} back={narrow.current ? APPS : undefined} aside={chooser}>
  <div class="flex flex-col gap-3.5 max-mid:gap-3">
    {#if narrow.current}{@render limits('h-11 w-full flex-none')}{/if}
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
      {@render rest(usage, limit)}
    {:else}
      <!-- One that is left alone on a line takes all of it. -->
      <div class="flex flex-none flex-wrap gap-3.5 *:flex-1 *:basis-55">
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
      {@render rest(usage, limit)}
    {/if}
  </div>
</SectionPage>
