<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import type { ConversationFolder } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import Confirm from '../ui/Confirm.svelte'
  import NameDialog from '../ui/NameDialog.svelte'
  import RowMenu from '../ui/RowMenu.svelte'

  type Props = { folder: ConversationFolder; size?: number }
  let { folder, size = 44 }: Props = $props()

  const app = useApp()
  let renaming = $state(false)
  let removing = $state(false)

  // A refusal is already logged by the connection, and the folder stays as it was.
  const ask = (question: Parameters<typeof app.ask>[0]) => void app.ask(question).catch(() => {})
</script>

<RowMenu
  label={t.folders.more(folder.name)}
  {size}
  items={[
    { name: t.folders.rename, chosen: () => (renaming = true) },
    { name: t.folders.remove, danger: true, chosen: () => (removing = true) },
  ]}
/>

{#if renaming}
  <NameDialog
    title={t.folders.rename}
    name={folder.name}
    onclose={() => (renaming = false)}
    onsave={(name) => {
      renaming = false
      ask({ type: 'putFolder', projectId: folder.projectId, id: folder.id, name })
    }}
  />
{/if}
{#if removing}
  <Confirm
    icon="trash"
    title={t.folders.removeTitle(folder.name)}
    text={t.folders.removeText}
    confirmLabel={t.folders.remove}
    onconfirm={() => {
      removing = false
      ask({ type: 'removeFolder', id: folder.id })
    }}
    oncancel={() => (removing = false)}
  />
{/if}
