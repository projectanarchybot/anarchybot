<script lang="ts">
  import { untrack } from 'svelte'
  import { useApp } from '../../lib/app.svelte'
  import { wholeFolder } from '../../lib/folders'
  import { t } from '../../lib/page-texts'
  import type { Upkeep } from '../../lib/protocol'
  import { why } from '../../lib/refusal'
  import FolderField from '../../projects/FolderField.svelte'
  import Dialog from '../../ui/Dialog.svelte'

  type Props = { folder: string; onclose: () => void; onchange: (upkeep: Upkeep) => void }
  let { folder, onclose, onchange }: Props = $props()

  const app = useApp()
  const words = $derived(t.preparing.care)

  let path = $state(untrack(() => `${folder}/`))
  let refused = $state<string>()
  let busy = $state(false)
  let field = $state<FolderField>()

  async function choose() {
    busy = true
    refused = undefined
    try {
      onchange(await app.ask({ type: 'setBotsFolder', path: wholeFolder(path) }))
      onclose()
    } catch (error) {
      refused = why(error)
      field?.focus()
    }
    busy = false
  }
</script>

<Dialog title={words.folder} submitLabel={words.useFolder} {busy} {onclose} onsubmit={choose}>
  <FolderField bind:this={field} bind:path bind:refused label={words.folder} note={words.folderNote} />
</Dialog>
