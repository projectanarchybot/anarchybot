<script module lang="ts">
  import { later } from './lib/lazy'

  // Only for who keeps folders.
  const folderCards = later(() => import('./folders/FolderCards.svelte'), true)
</script>

<script lang="ts">
  import ConversationCard from './folders/ConversationCard.svelte'
  import { foldersOf, keptIn } from './folders/folders'
  import NewFolderButton from './folders/NewFolderButton.svelte'
  import ActivityPill from './conversation/ActivityPill.svelte'
  import LinkPill from './conversation/LinkPill.svelte'
  import { useApp } from './lib/app.svelte'
  import type { Workspace } from './lib/protocol'
  import { t } from './lib/texts'
  import ProjectMenu from './projects/ProjectMenu.svelte'
  import Tabs from './Tabs.svelte'
  import Icon from './ui/Icon.svelte'
  import IconButton from './ui/IconButton.svelte'
  import Logo from './ui/Logo.svelte'
  import SpendCard from './ui/SpendCard.svelte'

  type Props = { workspace: Workspace }
  let { workspace }: Props = $props()

  const app = useApp()
  const PROJECTS = 'projects'
  /** Folders are of projects, which the simple screens do not show. */
  const folders = $derived(app.simple ? [] : foldersOf(workspace))
</script>

<div class="flex h-full w-full flex-col">
  <main class="flex min-h-0 flex-1 flex-col gap-3 overflow-y-auto px-4 pt-2 pb-2">
    <header class="flex h-13 flex-none items-center gap-2.5">
      <Logo />
      {#if app.simple}
        <h1 class="min-w-0 flex-1 truncate text-20 font-semibold">{t.conversations}</h1>
      {:else}
        <h1 class="flex min-w-0 flex-1">
          <button type="button" class="flex h-11 min-w-0 items-center gap-2.5 text-20 font-semibold" popovertarget={PROJECTS}>
            <span class="truncate">{workspace.project?.name ?? t.projects.open}</span>
            <Icon name="chevronDown" class="text-muted" />
          </button>
        </h1>
        <ProjectMenu {workspace} id={PROJECTS} top={60} />
        {#if app.participates && workspace.project}<NewFolderButton projectId={workspace.project.id} size={44} />{/if}
      {/if}
      <IconButton icon="search" label={t.openSearch} size={44} onclick={() => (app.searching = true)} />
      {#if app.participates}<IconButton icon="squarePen" label={t.newConversation} look="strong" size={44} href="#/nova" />{/if}
    </header>

    <LinkPill />
    {#each workspace.live as { conversationId, activity } (`${conversationId} ${activity.agentId}`)}
      <ActivityPill {conversationId} {activity} />
    {/each}

    <ul class="flex flex-1 flex-col gap-3" aria-label={t.conversations}>
      {#if folders.length > 0}
        {#await folderCards() then { default: FolderCards }}<FolderCards {workspace} {folders} />{/await}
      {/if}
      {#each keptIn(workspace) as conversation (conversation.id)}
        <li><ConversationCard {conversation} /></li>
      {/each}
    </ul>

    {#if workspace.spend && !app.simple}<SpendCard spend={workspace.spend} brief />{/if}
  </main>

  <Tabs />
</div>
