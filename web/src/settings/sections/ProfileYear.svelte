<script lang="ts">
  import { narrow, useApp } from '../../lib/app.svelte'
  import { now } from '../../lib/clock.svelte'
  import { latest } from '../../lib/latest.svelte'
  import { t } from '../../lib/page-texts'
  import { engineName } from '../../lib/texts'
  import Alert from '../../ui/Alert.svelte'
  import Bot from '../../ui/Bot.svelte'
  import Button from '../../ui/Button.svelte'
  import Spinner from '../../ui/Spinner.svelte'
  import { byWeekday, dayOfYear, HEIGHT, lastWeeks, shares, squares } from './year'

  /** The numbers of the year of the person who looks, which nobody else is told. */
  const app = useApp()
  const words = $derived(t.profileYear)

  /** Asked again by the person after a failure. */
  let tries = $state(0)
  const asked = latest(() => {
    void tries
    return () => app.ask({ type: 'myYear', offset: -new Date().getTimezoneOffset() })
  })
  const year = $derived(asked.value)
  const total = $derived(year?.days.reduce((sum, one) => sum + one, 0) ?? 0)
  const active = $derived(year?.days.filter((one) => one > 0).length ?? 0)
  const today = $derived((year?.days[dayOfYear(now())] ?? 0) > 0)
  const drawn = $derived(year && squares(year.year, year.days))

  /** The bots asked that are still there. */
  const bots = $derived(
    shares(year?.bots ?? []).flatMap((one) => {
      const agent = app.workspace?.agents.find((agent) => agent.id === one.agentId)
      return agent ? [{ ...one, agent }] : []
    }),
  )
  const top = $derived(bots.toSorted((one, other) => other.requests - one.requests)[0])
  const busiest = $derived.by(() => {
    if (!year) return
    const sums = byWeekday(year.year, year.days)
    // The first of January of 2023 was a Sunday.
    // Without the "-feira" of Portuguese, as one says it in a short line.
    return new Intl.DateTimeFormat(t.language, { weekday: 'long', timeZone: 'UTC' }).format(Date.UTC(2023, 0, 1 + sums.indexOf(Math.max(...sums)))).replace('-feira', '')
  })
  /** A narrow screen has room for the weeks up to today, and no more. */
  const shown = $derived(drawn && (narrow.current ? lastWeeks(year!.year, dayOfYear(now()), 30) : { x: 0, width: drawn.width }))
  const months = $derived([0, 2, 4, 6, 8, 10, 11].map((month) => new Intl.DateTimeFormat(t.language, { month: 'short', timeZone: 'UTC' }).format(Date.UTC(2023, month, 15)).replace('.', '')))
</script>

{#snippet number(name: string, value: number, note: string)}
  <div class="surface flex min-w-0 flex-1 flex-col rounded-[18px] p-3.5">
    <p class="text-13 text-muted">{name}</p>
    <p class="text-22 font-semibold tabular-nums">{value.toLocaleString(t.language)}</p>
    <p class="text-13 text-muted">{note}</p>
  </div>
{/snippet}

{#snippet highlight(name: string, value: string)}
  <div class="flex min-h-9 items-center gap-2">
    <dt class="flex-1 text-muted">{name}</dt>
    <dd class="font-medium">{value}</dd>
  </div>
{/snippet}

{#if asked.failure}
  <Alert>{asked.failure}</Alert>
  <Button class="h-11 flex-none self-start px-4.5" onclick={() => tries++}>{words.again}</Button>
{/if}
{#if !year}
  {#if !asked.failure}<Spinner label={words.loading} />{/if}
{:else if !year.ever}
  <p class="card flex-none text-muted">{words.never}</p>
{:else}
  <div class="flex flex-none gap-2 mid:gap-3">
    {@render number(words.requests, total, narrow.current ? words.inTheYear : words.thisYear)}
    {@render number(words.activeDays, active, narrow.current ? words.inTheYear : words.thisYear)}
    {#if narrow.current}
      {@render number(words.inARowShort, year.streak, words.days)}
    {:else}
      {@render number(words.inARow, year.streak, today ? words.includingToday : words.untilYesterday)}
    {/if}
  </div>
  {#if total === 0}
    <p class="card flex-none text-muted">{words.newYear(year.year)}</p>
  {:else if drawn && shown}
    <section class="card flex-none gap-2.5! rounded-3xl!" aria-label={words.activity}>
      <div class="flex flex-wrap items-baseline justify-between gap-2">
        <h2 class="text-16 font-semibold">{words.activity}</h2>
        <p class="text-13 text-muted max-mid:hidden">{words.legend}</p>
      </div>
      <svg class="w-full" viewBox="{shown.x} 0 {shown.width} {HEIGHT}" role="img" aria-label={words.activeIn(active, year.year)}>
        <path d={drawn.paths[0]} fill="var(--field)" />
        <path d={drawn.paths[1]} fill="var(--blue)" opacity="0.35" />
        <path d={drawn.paths[2]} fill="var(--blue)" opacity="0.65" />
        <path d={drawn.paths[3]} fill="var(--blue)" />
      </svg>
      {#if !narrow.current}
        <div class="flex justify-between text-12 text-muted" aria-hidden="true">
          {#each months as month (month)}<span>{month}</span>{/each}
        </div>
      {/if}
    </section>
    <div class="grid flex-none items-stretch gap-3 mid:grid-cols-2">
      <section class="card gap-1.5! rounded-3xl!" aria-label={words.highlights}>
        <h2 class="text-16 font-semibold">{words.highlights}</h2>
        <dl>
          {#if top}{@render highlight(words.topBot, top.agent.name)}{/if}
          {#if busiest}{@render highlight(words.busiestDay, busiest)}{/if}
          {#if top && !narrow.current}{@render highlight(words.provider, engineName(top.agent, app.workspace))}{/if}
        </dl>
      </section>
      <section class="card gap-1.5! rounded-3xl!" aria-label={words.perBot}>
        <h2 class="text-16 font-semibold">{words.perBot}</h2>
        <ul>
          {#each bots.slice(0, 5) as one (one.agentId)}
            <li class="flex min-h-9 items-center gap-2.5">
              <Bot agent={one.agent} size={24} />
              <span class="w-16 truncate font-medium">{one.agent.name}</span>
              <span class="h-2 min-w-0 flex-1 rounded-full bg-field" aria-hidden="true">
                <span class="block h-2 rounded-full" style:width="{one.share}%" style:background="var(--{one.agent.color})"></span>
              </span>
              <span class="w-9 text-right text-13 text-muted tabular-nums">{one.share}%</span>
            </li>
          {/each}
        </ul>
      </section>
    </div>
  {/if}
{/if}
