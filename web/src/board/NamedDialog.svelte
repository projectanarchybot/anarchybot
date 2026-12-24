<script lang="ts">
  import type { Snippet } from 'svelte'
  import type { Asking } from '../lib/asking.svelte'
  import { t } from '../lib/page-texts'
  import Alert from '../ui/Alert.svelte'
  import Dialog from '../ui/Dialog.svelte'
  import NameField from '../ui/NameField.svelte'

  /** A dialog that saves something of the board, which has a name before all else. */
  type Props = { title: string; saving: Asking; name: string; onsave: () => Promise<void>; onclose: () => void; children: Snippet }
  let { title, saving, name = $bindable(), onsave, onclose, children }: Props = $props()
</script>

<Dialog {title} submitLabel={t.form.save} busy={saving.busy} {onclose} onsubmit={() => name.trim() !== '' && void onsave()}>
  <div class="flex flex-col gap-4">
    {#if saving.failure}<Alert>{saving.failure}</Alert>{/if}
    <NameField bind:value={name} maxlength={200} />
    {@render children()}
  </div>
</Dialog>
