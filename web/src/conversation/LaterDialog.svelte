<script lang="ts">
  import { untrack } from 'svelte'
  import { t } from '../lib/page-texts'
  import { dateOf } from '../lib/page-format'
  import Alert from '../ui/Alert.svelte'
  import TextDialog from '../ui/TextDialog.svelte'

  /** A message kept for later: what it says and when it goes, in the zone of the person. */
  type Props = { title: string; submitLabel?: string; text: string; at: number; onclose: () => void; onsave: (text: string, at: number) => void }
  let { title, submitLabel, text, at, onclose, onsave }: Props = $props()

  const pad = (value: number) => String(value).padStart(2, '0')
  const starting = untrack(() => new Date(at))
  let day = $state(dateOf(starting.getTime()))
  let hour = $state(`${pad(starting.getHours())}:${pad(starting.getMinutes())}`)
  let past = $state(false)

  function save(written: string) {
    // Without a zone in it, a date and an hour are read where the person is.
    const chosen = new Date(`${day}T${hour}`).getTime()
    past = !(chosen > Date.now())
    if (!past) onsave(written, chosen)
  }
</script>

<TextDialog {title} {submitLabel} {text} label={t.later.field} {onclose} onsave={save}>
  <div class="flex gap-2">
    <input type="date" class="control h-12 min-w-0 flex-1 max-mid:text-16" aria-label={t.later.day} min={dateOf(Date.now())} required bind:value={day} />
    <input type="time" class="control h-12 w-32! flex-none max-mid:text-16" aria-label={t.later.hour} required bind:value={hour} />
  </div>
  {#if past}<Alert>{t.later.past}</Alert>{/if}
</TextDialog>
