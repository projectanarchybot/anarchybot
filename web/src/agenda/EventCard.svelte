<script lang="ts">
  import { roughNow } from '../lib/clock.svelte'
  import { daysBetween } from '../lib/format'
  import { dayOf, shortDay, weekdayName } from '../lib/page-format'
  import { t } from '../lib/page-texts'
  import Button from '../ui/Button.svelte'
  import Icon from '../ui/Icon.svelte'
  import type { IconSource } from '../ui/icons'
  import { more } from '../ui/moreIcons'
  import type { Entry } from './week'
  import { hoursOf } from './when'

  type Props = {
    entry: Entry
    /** Absent for one that is only read. */
    onchange?: () => void
    onremove?: () => void
  }
  let { entry, onchange, onremove }: Props = $props()

  const day = $derived.by(() => {
    const ahead = daysBetween(roughNow(), entry.startAt)
    if (ahead === 0) return t.agendaPage.today
    if (ahead === 1) return t.agendaPage.tomorrow
    return Math.abs(ahead) < 7 ? weekdayName(entry.startAt) : ahead < 0 ? dayOf(entry.startAt, roughNow()) : shortDay(entry.startAt)
  })
  const notes = $derived(entry.event?.notes ?? entry.item?.text)
  const calendar = $derived(entry.event ? t.agendaPage.calendarNamed(entry.event.calendar) : t.agendaPage.ours)
</script>

<article class="flex flex-col gap-2" aria-label={entry.title}>
  <p class="text-13 text-muted">{day}, {hoursOf(entry)}</p>
  <h2 class="text-20 font-semibold [overflow-wrap:anywhere]">{entry.title}</h2>
  {#snippet line(icon: IconSource, text: string)}
    <p class="flex min-h-7 items-center gap-2.5"><Icon name={icon} class="text-muted" size={18} /><span class="min-w-0 flex-1 [overflow-wrap:anywhere]">{text}</span></p>
  {/snippet}
  {#if entry.event?.place}{@render line(more.mapPin, entry.event.place)}{/if}
  {#if notes}{@render line(more.fileText, notes)}{/if}
  {@render line('calendar', calendar)}
  {#if onchange && onremove}
    <div class="flex gap-2">
      <Button class="h-11 flex-1" onclick={onchange}>{t.agendaPage.change}</Button>
      <Button class="h-11 flex-1" onclick={onremove}>{t.agendaPage.takeOut}</Button>
    </div>
  {/if}
</article>
