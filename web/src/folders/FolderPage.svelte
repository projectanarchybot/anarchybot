<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import type { Workspace } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import SectionPage from '../SectionPage.svelte'
  import ConversationCard from './ConversationCard.svelte'
  import FolderMenu from './FolderMenu.svelte'
  import { foldersOf, keptIn } from './folders'

  type Props = { workspace: Workspace; id: string }
  let { workspace, id }: Props = $props()

  const app = useApp()
  const folder = $derived(foldersOf(workspace).find((one) => one.id === id))

  // Removed here or elsewhere, or of another project: there is nothing to show at this address.
  $effect(() => {
    if (!folder) location.replace('#/')
  })
</script>

{#snippet menu()}
  {#if folder && app.participates}<FolderMenu {folder} />{/if}
{/snippet}

{#if folder}
  <SectionPage title={folder.name} back="#/" aside={menu}>
    <ul class="flex flex-col gap-3">
      {#each keptIn(workspace, folder.id) as conversation (conversation.id)}
        <li><ConversationCard {conversation} /></li>
      {:else}
        <li class="text-muted">{t.folders.empty}</li>
      {/each}
    </ul>
  </SectionPage>
{/if}
