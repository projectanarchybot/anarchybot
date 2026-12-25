<script lang="ts">
  import { roughNow } from '../lib/clock.svelte'
  import { dateOf } from '../lib/page-format'
  import { t } from '../lib/page-texts'
  import { dragged } from '../folders/drag'
  import IconTile from '../ui/IconTile.svelte'
  import RowMenu from '../ui/RowMenu.svelte'
  import { onDay, TONES, type Entry } from './week'
  import { dayTitle, dayWord, hoursOf, shortWeekday } from './when'

  type Props = {
    /** Whole weeks, of which `month` is the one shown. */
    days: number[]
    month: number
    entries: Entry[]
    /** The day whose things are listed under the month. */
    picked: number
    onpick: (day: number) => void
    onchoose: (id: string) => void
    movable: (entry: Entry) => boolean
    /** Carried to another day with the mouse. */
    ondrop: (id: string, day: string) => void
    /** Asked from the menu, for who does not drag. */
    onmove: (entry: Entry) => void
  }
  let { days, month, entries, picked, onpick, onchoose, movable, ondrop, onmove }: Props = $props()

  const appointment = dragged('application/x-anarchy-appointment')

  const today = $derived(dateOf(roughNow()))
  const shown = $derived(new Date(month).getMonth())
  const cells = $derived(
    days.map((at) => {
      const day = dateOf(at)
      return { at, day, list: entries.filter((one) => onDay(one, day)) }
    }),
  )
  const listed = $derived(entries.filter((one) => onDay(one, dateOf(picked))))
</script>

<div class="flex min-h-0 flex-1 flex-col gap-2 overflow-y-auto">
  <div class="grid flex-none grid-cols-7 text-center text-12 text-muted" aria-hidden="true">
    {#each cells.slice(0, 7) as cell (cell.day)}<span>{shortWeekday(cell.at)}</span>{/each}
  </div>
  <div class="grid flex-none grid-cols-7" role="group" aria-label={t.agendaPage.days}>
    {#each cells as cell (cell.day)}
      <button
        type="button"
        class="flex h-12 min-w-0 flex-col items-center justify-center gap-0.5 rounded-2xl"
        aria-pressed={cell.at === picked}
        aria-label={cell.list.length > 0 ? `${dayTitle(cell.at)}, ${t.agendaPage.marked(cell.list.length)}` : dayTitle(cell.at)}
        onclick={() => onpick(cell.at)}
        {@attach appointment.takes((id) => ondrop(id, cell.day))}
      >
        <span
          class={[
            'flex size-7.5 items-center justify-center rounded-full font-semibold tabular-nums',
            cell.day === today ? 'bg-strong text-on-strong' : cell.at === picked && 'bg-field',
            new Date(cell.at).getMonth() !== shown && cell.day !== today && 'text-muted',
          ]}
        >
          {new Date(cell.at).getDate()}
        </span>
        <span class="flex h-1.5 gap-0.5">
          {#each cell.list.slice(0, 3) as entry (entry.id)}<span class={['size-1.5 rounded-full', TONES[entry.tone].dot]}></span>{/each}
        </span>
      </button>
    {/each}
  </div>

  <ul class="flex flex-col gap-2 border-t border-line pt-2" aria-label={dayTitle(picked)}>
    {#each listed as entry (entry.id)}
      {const move = $derived(movable(entry))}
      <li class="flex min-h-16 items-center gap-2 rounded-[20px] surface pr-2" draggable={move} ondragstart={(event) => appointment.carry(event, entry.id)}>
        <button type="button" class="flex min-h-16 min-w-0 flex-1 items-center gap-3.5 px-3.5 text-left" onclick={() => onchoose(entry.id)}>
          <IconTile icon="calendar" tone={entry.tone} />
          <span class="flex min-w-0 flex-1 flex-col">
            <span class="truncate text-15 leading-5 font-semibold">{entry.title}</span>
            <span class="truncate text-13 text-muted">{dayWord(entry.startAt, roughNow())}, {hoursOf(entry)}</span>
          </span>
        </button>
        {#if move}
          <RowMenu label="{t.agendaPage.moveDay}: {entry.title}" size={44} items={[{ name: t.agendaPage.moveDay, chosen: () => onmove(entry) }]} />
        {/if}
      </li>
    {:else}
      <li class="text-muted">{t.agendaPage.nothing}</li>
    {/each}
  </ul>
</div>
