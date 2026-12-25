<script lang="ts">
  import { untrack } from 'svelte'
  import { t } from '../lib/page-texts'
  import Dialog from '../ui/Dialog.svelte'
  import Field from '../ui/Field.svelte'
  import type { Entry } from './week'

  type Props = { entry: Entry; onclose: () => void; onsave: (day: string) => void }
  let { entry, onclose, onsave }: Props = $props()

  let day = $state(untrack(() => entry.day))
</script>

<Dialog title={t.agendaPage.moveTitle(entry.title)} submitLabel={t.form.save} width={420} {onclose} onsubmit={() => day && onsave(day)}>
  <Field label={t.agendaPage.day}>
    {#snippet children(field)}
      <input type="date" required class="control h-12 max-mid:text-16" {...field} bind:value={day} />
    {/snippet}
  </Field>
</Dialog>
