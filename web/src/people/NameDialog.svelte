<script lang="ts">
  import { untrack } from 'svelte'
  import { t } from '../lib/page-texts'
  import Dialog from '../ui/Dialog.svelte'
  import NameField from '../ui/NameField.svelte'

  type Props = { name: string; onclose: () => void; onsave: (name: string) => void }
  let { name, onclose, onsave }: Props = $props()

  let draft = $state(untrack(() => name))
</script>

<Dialog title={t.people.rename} submitLabel={t.form.save} {onclose} onsubmit={() => draft.trim() !== '' && onsave(draft.trim())}>
  <NameField bind:value={draft} maxlength={40} />
</Dialog>
