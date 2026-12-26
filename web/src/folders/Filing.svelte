<script module lang="ts">
  import { t } from '../lib/page-texts'
  import type { FolderChange, ListFolder } from '../lib/protocol'
  import { more } from '../ui/moreIcons'

  /** What is being asked about the folder of one thing. */
  export type Asked = 'move' | 'new' | undefined

  /** What the menu of a thing offers about folders, the way that does not take dragging. */
  export function filingItems(folders: ListFolder[], id: string, onchange: (change: FolderChange) => void, ask: (what: Asked) => void) {
    const folder = folders.find((one) => one.items.includes(id))
    const at = folder?.items.indexOf(id) ?? 0
    const step = (by: 1 | -1) => () => onchange({ do: 'file', item: id, folder: folder!.id, before: folder!.items[by < 0 ? at - 1 : at + 2] })
    return [
      ...(folders.length > 0 ? [{ name: t.listFolders.moveTo, icon: 'folder' as const, chosen: () => ask('move') }] : []),
      { name: t.folders.create, icon: 'folderPlus' as const, chosen: () => ask('new') },
      ...(folder && at > 0 ? [{ name: t.listFolders.itemUp, icon: 'arrowUp' as const, chosen: step(-1) }] : []),
      ...(folder && at < folder.items.length - 1 ? [{ name: t.listFolders.itemDown, icon: more.arrowDown, chosen: step(1) }] : []),
    ]
  }
</script>

<script lang="ts">
  import { newId } from '../lib/route'
  import NameDialog from '../ui/NameDialog.svelte'
  import MoveDialog from './MoveDialog.svelte'

  type Props = { asked: Asked; folders: ListFolder[]; id: string; onchange: (change: FolderChange) => void }
  let { asked = $bindable(), folders, id, onchange }: Props = $props()

  const file = (folder?: string) => onchange({ do: 'file', item: id, folder })

  function make(name: string) {
    const folder = newId()
    onchange({ do: 'save', id: folder, name })
    file(folder)
    asked = undefined
  }
</script>

{#if asked === 'move'}
  <MoveDialog current={folders.find((one) => one.items.includes(id))?.id} {folders} onmove={file} onclose={() => (asked = undefined)} />
{:else if asked === 'new'}
  <NameDialog title={t.folders.create} onclose={() => (asked = undefined)} onsave={make} />
{/if}
