<script lang="ts">
  import { untrack } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { t } from '../lib/page-texts'
  import type { Calendar, Question } from '../lib/protocol'
  import { newId } from '../lib/route'
  import Alert from '../ui/Alert.svelte'
  import Dialog from '../ui/Dialog.svelte'
  import Field from '../ui/Field.svelte'
  import NameField from '../ui/NameField.svelte'
  import Select from '../ui/Select.svelte'
  import SwitchLine from '../ui/SwitchLine.svelte'
  import type { Entry } from './week'

  /** `entry` is what is changed; without it something new is made, on `day` to begin with. */
  type Props = { calendars: Calendar[]; entry?: Entry; day: string; onclose: () => void }
  let { calendars, entry, day: first, onclose }: Props = $props()

  const app = useApp()
  const saving = new Asking()

  // What the dialog opened with, not what arrives while it is filled in.
  const start = untrack(() => entry)
  /** Only those that take events. */
  const writable = untrack(() => calendars.filter((one) => one.kind === 'caldav'))
  const clock = (at: number) => new Intl.DateTimeFormat('en-GB', { hour: '2-digit', minute: '2-digit' }).format(at)

  let title = $state(start?.title ?? '')
  /** The name of a calendar, or nothing for a reminder kept here. */
  let where = $state(start ? (start.event?.calendar ?? '') : (writable[0]?.name ?? ''))
  let day = $state(start?.day ?? untrack(() => first))
  let from = $state(start && !start.allDay ? clock(start.startAt) : '')
  let to = $state(start?.event && !start.allDay ? clock(start.endAt) : '')
  let place = $state(start?.event?.place ?? '')
  let notes = $state(start?.event?.notes ?? start?.item?.text ?? '')
  let ring = $state(start?.item?.ring !== undefined)

  const ofOurs = $derived(where === '')
  /** Only a reminder rings, where there are calls. */
  const rings = $derived(ofOurs && app.workspace?.calls && (start?.item?.kind ?? 'reminder') === 'reminder')

  function question(): Question {
    const begins = from ? `${day}T${from}` : day
    if (ofOurs) {
      const item = start?.item
      const written = { title: title.trim(), text: notes.trim(), date: begins, ...(rings && ring !== (item?.ring !== undefined) && { ring }) }
      return { type: 'saveItem', item: item ? { ...written, id: item.id, version: item.version } : { ...written, id: newId(), version: 0, kind: 'reminder' } }
    }
    const ends = to && from ? `${day}T${to}` : undefined
    const written = { title: title.trim(), start: begins, end: ends, place: place.trim(), notes: notes.trim() }
    return { type: 'putEvent', event: start?.event ? { ...written, id: start.event.id } : { ...written, calendar: where } }
  }

  async function save() {
    if (title.trim() !== '' && (await saving.run(() => app.ask(question())))) onclose()
  }
</script>

<Dialog title={start ? t.agendaPage.changeTitle : t.agendaPage.newTitle} submitLabel={t.form.save} busy={saving.busy} {onclose} onsubmit={() => void save()}>
  <div class="flex flex-col gap-4">
    {#if saving.failure}<Alert>{saving.failure}</Alert>{/if}
    <NameField bind:value={title} maxlength={200} />
    {#if !start && writable.length > 0}
      <Field label={t.agendaPage.where}>
        {#snippet children(field)}
          <Select class="w-full" {...field} value={where} onchoose={(chosen) => (where = chosen)}>
            {#each writable as one (one.id)}<option value={one.name}>{one.name}</option>{/each}
            <option value="">{t.agendaPage.ours}</option>
          </Select>
        {/snippet}
      </Field>
    {/if}
    {#snippet input(label: string, type: 'date' | 'time', value: string, set: (value: string) => void, required = false)}
      <Field {label}>
        {#snippet children(field)}
          <input {type} {required} class="control h-12 max-mid:text-16" {...field} bind:value={() => value, set} />
        {/snippet}
      </Field>
    {/snippet}
    {@render input(t.agendaPage.day, 'date', day, (value) => (day = value), true)}
    <div class="flex gap-3">
      <div class="min-w-0 flex-1">{@render input(t.agendaPage.from, 'time', from, (value) => (from = value))}</div>
      {#if !ofOurs}<div class="min-w-0 flex-1">{@render input(t.agendaPage.to, 'time', to, (value) => (to = value))}</div>{/if}
    </div>
    {#if !ofOurs}
      <Field label={t.agendaPage.place}>
        {#snippet children(field)}
          <input class="control h-12 max-mid:text-16" {...field} bind:value={place} />
        {/snippet}
      </Field>
    {/if}
    <Field label={t.agendaPage.notes}>
      {#snippet children(field)}
        <textarea class="control min-h-20 py-3 max-mid:text-16" {...field} bind:value={notes}></textarea>
      {/snippet}
    </Field>
    {#if rings}
      <SwitchLine name={t.things.ringMe} help={t.things.ringMeHelp} get={() => ring} set={(on) => (ring = on)} />
    {/if}
    {#if start?.event?.repeats}<p class="text-13 text-muted">{t.agendaPage.repeats}</p>{/if}
  </div>
</Dialog>
