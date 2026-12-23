<script lang="ts">
  import { SvelteSet } from 'svelte/reactivity'
  import { useApp } from '../lib/app.svelte'
  import type { ConversationFolder, Workspace } from '../lib/protocol'
  import { t } from '../lib/texts'
  import { remembered } from '../lib/storage'
  import { takesBot } from '../shell/arranging'
  import Icon from '../ui/Icon.svelte'
  import { more } from '../ui/moreIcons'
  import ConversationLink from './ConversationLink.svelte'
  import { takesConversation } from './drag'
  import FolderMenu from './FolderMenu.svelte'
  import { keptIn } from './folders'

  type Props = { workspace: Workspace; folders: ConversationFolder[] }
  let { workspace, folders }: Props = $props()

  const app = useApp()
  const key = (id: string) => `folder:${id}`
  /** Which ones are open is of this device alone. */
  const open = new SvelteSet<string>()
  $effect.pre(() => {
    for (const { id } of folders) if (remembered.read(key(id))) open.add(id)
  })

  function turn(id: string) {
    const opening = !open.has(id)
    if (opening) open.add(id)
    else open.delete(id)
    remembered.write(key(id), opening ? 'open' : undefined)
  }
</script>

<!-- The folders of the column beside, each with what it holds under it. -->
{#each folders as folder (folder.id)}
  {const inside = $derived(keptIn(workspace, folder.id))}
  {const shown = $derived(open.has(folder.id))}
  <li
    {@attach takesConversation((id) => app.moveConversation(id, folder.id))}
    {@attach takesBot(folder.id)}
    class="rounded-[14px] data-dropping:bg-blue-soft"
  >
    <div class="group flex h-10 items-center">
      <button
        type="button"
        class="flex h-full min-w-0 flex-1 items-center gap-2 rounded-[14px] px-3 text-left font-medium text-muted hover:text-ink"
        aria-expanded={shown}
        onclick={() => turn(folder.id)}
      >
        <Icon name={shown ? 'chevronDown' : more.chevronRight} size={15} />
        <Icon name="folder" size={17} />
        <span class="min-w-0 flex-1 truncate">{folder.name}</span>
        {#if !shown && inside.some((one) => one.waiting)}
          <span class="size-2 flex-none rounded-full bg-orange"><span class="sr-only">{t.waitingForYou}</span></span>
        {/if}
        <span class="text-12 tabular-nums">{inside.length}</span>
      </button>
      {#if app.participates}
        <span class="opacity-0 group-focus-within:opacity-100 group-hover:opacity-100 has-[:popover-open]:opacity-100 pointer-coarse:opacity-100">
          <FolderMenu {folder} size={32} />
        </span>
      {/if}
    </div>
    {#if shown}
      <ul class="flex flex-col gap-0.5">
        {#each inside as conversation (conversation.id)}
          <li><ConversationLink {conversation} class="pl-9" /></li>
        {/each}
      </ul>
    {/if}
  </li>
{/each}
