<script lang="ts">
  import { untrack } from 'svelte'
  import { t } from '../lib/page-texts'
  import Dialog from './Dialog.svelte'
  import NameField from './NameField.svelte'

  type Props = { title: string; name?: string; onclose: () => void; onsave: (name: string) => void }
  let { title, name = '', onclose, onsave }: Props = $props()

  let draft = $state(untrack(() => name))
</script>

<Dialog {title} submitLabel={t.form.save} {onclose} onsubmit={() => draft.trim() !== '' && onsave(draft.trim())}>
  <NameField bind:value={draft} maxlength={40} />
</Dialog>
