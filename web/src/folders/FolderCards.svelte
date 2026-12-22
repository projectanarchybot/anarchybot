<script lang="ts">
  import type { ConversationFolder, Workspace } from '../lib/protocol'
  import { folderHref } from '../lib/route'
  import { t } from '../lib/texts'
  import Icon from '../ui/Icon.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import { more } from '../ui/moreIcons'
  import { keptIn } from './folders'

  type Props = { workspace: Workspace; folders: ConversationFolder[] }
  let { workspace, folders }: Props = $props()
</script>

<!-- The folders in the list of a phone, before the loose conversations. -->
{#each folders as folder (folder.id)}
  {const inside = $derived(keptIn(workspace, folder.id))}
  <li>
    <a href={folderHref(folder.id)} class="flex h-16 items-center gap-3 rounded-[22px] surface px-3.5">
      <IconTile icon="folder" tone="field" />
      <span class="min-w-0 flex-1 truncate text-15 font-semibold">{folder.name}</span>
      {#if inside.some((one) => one.waiting)}
        <span class="size-2 flex-none rounded-full bg-orange"><span class="sr-only">{t.waitingForYou}</span></span>
      {/if}
      <span class="text-13 text-muted tabular-nums">{inside.length}</span>
      <Icon name={more.chevronRight} class="text-muted" />
    </a>
  </li>
{/each}
