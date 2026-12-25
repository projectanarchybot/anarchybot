<script lang="ts">
  import { untrack } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import { parentFolder, wholeFolder } from '../lib/folders'
  import type { Workspace } from '../lib/protocol'
  import { why } from '../lib/refusal'
  import { t } from '../lib/page-texts'
  import Dialog from '../ui/Dialog.svelte'
  import FolderField from './FolderField.svelte'

  type Props = { workspace: Workspace }
  let { workspace }: Props = $props()

  const app = useApp()

  /** Starts beside the folder in use, where the next one most likely is. */
  let path = $state(untrack(() => (workspace.project ? `${parentFolder(workspace.project.path)}/` : '~/')))
  let refused = $state<string | undefined>()
  let busy = $state(false)
  let field = $state<FolderField>()

  async function open() {
    busy = true
    refused = undefined
    try {
      await app.changeProject(await app.ask({ type: 'addProject', path: wholeFolder(path) }))
      app.openingFolder = false
    } catch (error) {
      refused = why(error)
      field?.focus()
    }
    busy = false
  }
</script>

<Dialog title={t.projects.open} submitLabel={t.projects.openFolder} {busy} onclose={() => (app.openingFolder = false)} onsubmit={open}>
  <FolderField bind:this={field} bind:path bind:refused label={t.projects.path} note={t.projects.agentsStayInside} />
</Dialog>
