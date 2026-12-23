<script lang="ts">
  import type { Snippet } from 'svelte'
  import { roughNow } from '../lib/clock.svelte'
  import { daysBetween, timeOfDay } from '../lib/format'
  import { dateOf, weekdayName } from '../lib/page-format'
  import { t } from '../lib/page-texts'
  import Button from '../ui/Button.svelte'
  import { onDay, TONES, type Entry } from './week'
  import { dayTitle, narrowWeekday } from './when'

  type Props = {
    days: number[]
    entries: Entry[]
    /** The first day listed. */
    from: number
    onfrom: (day: number) => void
    onchoose: (id: string) => void
    onweek: (by: number) => void
    /** Between the days and what is in them. */
    children: Snippet
  }
  let { days, entries, from, onfrom, onchoose, onweek, children }: Props = $props()

  const groups = $derived(
    days
      .filter((day) => day >= from)
      .map((day) => ({ day, list: entries.filter((one) => onDay(one, dateOf(day))) }))
      .filter((group) => group.list.length > 0),
  )

  function heading(day: number): string {
    const ahead = daysBetween(roughNow(), day)
    if (ahead === 0) return t.agendaPage.today
    if (ahead === 1) return t.agendaPage.tomorrow
    return `${weekdayName(day)}, ${new Date(day).getDate()}`
  }

  /** What is said under the title: where it is, what kind of thing of ours, or until when. */
  function detail(entry: Entry): string {
    if (entry.item) return entry.item.kind === 'task' ? t.agendaPage.task : t.agendaPage.reminder
    if (entry.event?.place) return entry.event.place
    return entry.allDay ? t.agendaPage.allDay : t.agendaPage.until(timeOfDay(entry.endAt))
  }
</script>

<div class="flex gap-1" role="group" aria-label={t.agendaPage.days}>
  {#each days as day (day)}
    <button
      type="button"
      class={['flex h-15 min-w-0 flex-1 flex-col items-center justify-center gap-0.5 rounded-[18px]', day === from && 'bg-strong text-on-strong']}
      aria-pressed={day === from}
      onclick={() => onfrom(day)}
    >
      <span class={['text-12 leading-4', day !== from && 'text-muted']} aria-hidden="true">{narrowWeekday(day)}</span>
      <span class="text-16 font-semibold tabular-nums" aria-hidden="true">{new Date(day).getDate()}</span>
      <span class="sr-only">{dayTitle(day)}</span>
    </button>
  {/each}
</div>

{@render children()}

{#each groups as group (group.day)}
  <section class="flex flex-col gap-2" aria-label={heading(group.day)}>
    <h2 class="text-13 font-medium text-muted">{heading(group.day)}</h2>
    <ul class="flex flex-col gap-2">
      {#each group.list as entry (entry.id)}
        <li>
          <button type="button" class="flex min-h-16 w-full items-center gap-3.5 rounded-[20px] surface px-3.5 text-left" onclick={() => onchoose(entry.id)}>
            <span class="w-11 flex-none font-semibold tabular-nums">{entry.allDay ? '' : timeOfDay(entry.startAt)}</span>
            <span class={['h-9 w-1 flex-none rounded-sm', TONES[entry.tone].dot]}></span>
            <span class="flex min-w-0 flex-1 flex-col">
              <span class="truncate text-15 leading-5 font-semibold">{entry.title}</span>
              <span class="truncate text-13 text-muted">{detail(entry)}</span>
            </span>
          </button>
        </li>
      {/each}
    </ul>
  </section>
{:else}
  <p class="text-muted">{t.agendaPage.nothing}</p>
{/each}

<div class="flex justify-between gap-2">
  <Button look="quiet" class="h-11 px-2" onclick={() => onweek(-1)}>{t.agendaPage.previousWeek}</Button>
  <Button look="quiet" class="h-11 px-2" onclick={() => onweek(1)}>{t.agendaPage.nextWeek}</Button>
</div>
