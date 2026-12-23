<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { t } from '../lib/page-texts'
  import type { Calendar } from '../lib/protocol'
  import { AGENDA, LINK_ID } from '../lib/route'
  import Switch from '../ui/Switch.svelte'
  import { calendarTone, TONES, type Tone } from './week'

  type Props = {
    calendars: Calendar[]
    /** The ids not shown on this device; the things of ours have `OURS`. */
    hidden: ReadonlySet<string>
    ours: string
    onshow: (id: string, shown: boolean) => void
  }
  let { calendars, hidden, ours, onshow }: Props = $props()

  const app = useApp()
  const rows = $derived([
    ...calendars.map((one, index) => ({ id: one.id, name: one.name, tone: calendarTone(index) as Tone, error: one.error })),
    { id: ours, name: t.agendaPage.ours, tone: 'violet' as const, error: undefined },
  ])
</script>

<section class="flex flex-none flex-col gap-1 rounded-[24px] surface p-4.5" aria-labelledby="calendars">
  <header class="flex h-8 items-center">
    <h2 class="flex-1 text-16 font-semibold" id="calendars">{t.agendaPage.calendars}</h2>
    {#if app.participates}<a class="flex h-10 items-center px-2 font-medium text-muted" href="{AGENDA}/{LINK_ID}">{t.agendaPage.linkAnother}</a>{/if}
  </header>
  <ul>
    {#each rows as row (row.id)}
      <li>
        <label class="flex min-h-9 cursor-pointer items-center gap-3 max-mid:min-h-11">
          <span class={['size-2.5 flex-none rounded-full', TONES[row.tone].dot]}></span>
          <span class="min-w-0 flex-1 truncate">{row.name}</span>
          <Switch aria-label={t.agendaPage.show(row.name)} bind:checked={() => !hidden.has(row.id), (on) => onshow(row.id, on)} />
        </label>
        {#if row.error}<p class="pb-1 text-13 text-orange-ink">{t.linking.errors[row.error]}</p>{/if}
      </li>
    {/each}
  </ul>
</section>
