<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { t } from '../lib/page-texts'
  import Button from '../ui/Button.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import SaveDialog from './SaveDialog.svelte'

  /** The folders of the server a bot is kept to. The server checks each and holds the bot to them. */
  type Props = { agentId: string; name: string; folders: string[]; onsaved: (folders: string[]) => void; onclose: () => void }
  let { agentId, name, folders, onsaved, onclose }: Props = $props()

  const app = useApp()
  const listId = $props.id()
  // svelte-ignore state_referenced_locally
  let chosen = $state.raw(folders)
  let written = $state('')

  function add() {
    const folder = written.trim()
    if (folder !== '' && !chosen.includes(folder)) chosen = [...chosen, folder]
    written = ''
  }

  async function save() {
    add()
    await app.ask({ type: 'setBotFolders', agentId, folders: chosen })
    onsaved(chosen)
  }
</script>

<SaveDialog title={t.inside.foldersTitle} onsave={save} {onclose}>
  <p class="text-13 text-muted">{t.inside.foldersNote(name)}</p>
  <ul class="flex flex-col gap-1.5">
    {#each chosen as folder (folder)}
      <li class="flex min-h-12 items-center gap-2 rounded-2xl bg-field pr-1 pl-3.5">
        <span class="min-w-0 flex-1 truncate font-mono text-13" title={folder}>{folder}</span>
        <IconButton icon="x" label={t.inside.removeFolder(folder)} iconSize={16} onclick={() => (chosen = chosen.filter((other) => other !== folder))} />
      </li>
    {/each}
  </ul>
  <div class="flex gap-2">
    <!-- Enter adds the folder, and does not save the card yet. -->
    <input
      class="control h-11 min-w-0 flex-1 max-mid:text-16"
      autocomplete="off"
      aria-label={t.inside.folderPath}
      placeholder={t.inside.folderPath}
      list={listId}
      bind:value={written}
      onkeydown={(event) => {
        if (event.key !== 'Enter') return
        event.preventDefault()
        add()
      }}
    />
    <datalist id={listId}>
      {#each app.workspace?.projects ?? [] as project (project.id)}
        <option value={project.path}></option>
      {/each}
    </datalist>
    <Button class="h-11 px-4" onclick={add}>{t.inside.addFolder}</Button>
  </div>
</SaveDialog>
