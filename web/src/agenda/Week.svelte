<script lang="ts">
  import { roughNow } from '../lib/clock.svelte'
  import { dateOf } from '../lib/page-format'
  import { t } from '../lib/page-texts'
  import { hourOf, hourRange, onDay, sideBySide, TONES, type Entry, type Proposed } from './week'
  import { dayTitle, hoursOf, shortWeekday } from './when'

  type Props = {
    days: number[]
    entries: Entry[]
    /** What bots ask to put there, drawn as not yet there. */
    proposals: Proposed[]
    chosen?: string
    onchoose: (id: string) => void
  }
  let { days, entries, proposals, chosen, onchoose }: Props = $props()

  /** The height of an hour, and where the line of the first one is. */
  const HOUR = 56
  const TOP = 12

  const today = $derived(dateOf(roughNow()))
  const timed = $derived(entries.filter((one) => !one.allDay))
  const whole = $derived(entries.filter((one) => one.allDay))
  const range = $derived(hourRange([...timed, ...proposals.filter((one) => !one.allDay)]))
  const hours = $derived(Array.from({ length: range[1] - range[0] + 1 }, (_, index) => range[0] + index))
  const top = (hour: number) => (hour - range[0]) * HOUR + TOP
  const height = (span: { startAt: number; endAt: number }) => Math.max(HOUR / 2, ((span.endAt - span.startAt) / 3_600_000) * HOUR) - 3
  const columns = $derived(
    days.map((at) => {
      const day = dateOf(at)
      return {
        at,
        day,
        entries: sideBySide(timed.filter((one) => onDay(one, day))),
        whole: whole.filter((one) => onDay(one, day)),
        proposals: proposals.filter((one) => dateOf(one.startAt) === day),
      }
    }),
  )
</script>

<!-- The days across, the hours down. Each day is a list of its own to whoever hears it. -->
<div class="flex min-h-0 flex-1 flex-col">
  <div class="flex h-12 flex-none pl-14" aria-hidden="true">
    {#each columns as column (column.day)}
      <div class="flex min-w-0 flex-1 items-center justify-center gap-2 max-wide:gap-1">
        <span class={['text-13 font-medium', column.day === today ? 'text-ink' : 'text-muted']}>{shortWeekday(column.at)}</span>
        <span class={['flex size-8 flex-none items-center justify-center rounded-full font-semibold tabular-nums', column.day === today && 'bg-strong text-on-strong']}>
          {new Date(column.at).getDate()}
        </span>
      </div>
    {/each}
  </div>

  {#if whole.length > 0}
    <div class="flex flex-none pb-1 pl-14">
      {#each columns as column (column.day)}
        <ul class="flex min-w-0 flex-1 flex-col gap-1 px-0.75" aria-label="{dayTitle(column.at)}, {t.agendaPage.allDay}">
          {#each column.whole as entry (entry.id)}
            <li class="min-w-0">
              <button type="button" class={['w-full truncate rounded-lg px-2 py-1 text-left text-13 font-semibold', TONES[entry.tone].block]} aria-pressed={entry.id === chosen} onclick={() => onchoose(entry.id)}>
                {entry.title}
              </button>
            </li>
          {/each}
        </ul>
      {/each}
    </div>
  {/if}

  <div class="min-h-0 flex-1 overflow-y-auto">
    <div class="relative" style:height="{(range[1] - range[0] + 1) * HOUR}px">
      {#each hours as hour (hour)}
        <div class="pointer-events-none absolute inset-x-0 h-14" style:top="{(hour - range[0]) * HOUR}px" aria-hidden="true">
          <span class="absolute top-1 left-0 text-12 text-muted tabular-nums">{hour}:00</span>
          <span class="absolute top-3 right-0 left-14 h-px bg-line"></span>
        </div>
      {/each}
      <div class="absolute inset-y-0 right-0 left-14 flex">
        {#each columns as column (column.day)}
          <section class="relative min-w-0 flex-1" aria-label={dayTitle(column.at)}>
            <ul>
              {#each column.entries as entry (entry.id)}
                <li>
                  <button
                    type="button"
                    class={['absolute flex flex-col justify-start overflow-hidden rounded-xl px-2.5 py-2 text-left text-13 leading-[17px] font-semibold [overflow-wrap:anywhere] max-wide:px-1 max-wide:text-12', TONES[entry.tone].block, entry.id === chosen && 'ring-2 ring-blue']}
                    style:top="{top(hourOf(entry.startAt)) + 1}px"
                    style:height="{height(entry)}px"
                    style:left="calc({(entry.lane / entry.lanes) * 100}% + 3px)"
                    style:width="calc({100 / entry.lanes}% - 6px)"
                    aria-pressed={entry.id === chosen}
                    onclick={() => onchoose(entry.id)}
                  >
                    <span class="flex flex-col">{entry.title}<span class="sr-only">, {hoursOf(entry)}</span></span>
                  </button>
                </li>
              {/each}
            </ul>
            {#each column.proposals as proposal (proposal.startAt)}
              <p
                class="absolute inset-x-0.75 overflow-hidden rounded-xl border-[1.5px] border-orange bg-panel px-2.5 py-2 text-13 leading-[17px] font-semibold text-orange-ink [overflow-wrap:anywhere] max-wide:px-1 max-wide:text-12"
                style:top="{top(hourOf(proposal.startAt)) + 1}px"
                style:height="{height(proposal)}px"
              >
                {t.agendaPage.maybe(proposal.title)}
              </p>
            {/each}
            {#if column.day === today && hourOf(roughNow()) >= range[0] && hourOf(roughNow()) <= range[1]}
              <span class="pointer-events-none absolute inset-x-0 h-1 rounded-sm bg-blue" style:top="{top(hourOf(roughNow())) - 1}px" aria-hidden="true"></span>
            {/if}
          </section>
        {/each}
      </div>
    </div>
  </div>
</div>
