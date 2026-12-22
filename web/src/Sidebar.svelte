<script module lang="ts">
  import { later } from './lib/lazy'

  // Only for who keeps folders.
  const folderList = later(() => import('./folders/FolderList.svelte'))
</script>

<script lang="ts">
  import ConversationLink from './folders/ConversationLink.svelte'
  import { takesConversation } from './folders/drag'
  import { foldersOf, keptIn } from './folders/folders'
  import NewFolderButton from './folders/NewFolderButton.svelte'
  import { useApp } from './lib/app.svelte'
  import { parentFolder } from './lib/folders'
  import type { Workspace } from './lib/protocol'
  import { AGENTS, REQUESTS, sectionOf, type Route } from './lib/route'
  import { sections } from './lib/sections'
  import { t } from './lib/texts'
  import ProjectMenu from './projects/ProjectMenu.svelte'
  import Count from './ui/Count.svelte'
  import Icon from './ui/Icon.svelte'
  import IconButton from './ui/IconButton.svelte'
  import IconTile from './ui/IconTile.svelte'
  import type { IconName } from './ui/icons'
  import Logo from './ui/Logo.svelte'
  import SpendCard from './ui/SpendCard.svelte'

  type Props = { workspace: Workspace }
  let { workspace }: Props = $props()

  const app = useApp()
  const PROJECTS = 'projects'
  const folders = $derived(foldersOf(workspace))
</script>

{#snippet section(icon: IconName, label: string, page: Route['page'], href: string, count = 0)}
  {const current = $derived(page === sectionOf(app.route.page))}
  <a
    class={[
      'flex h-10.5 w-full items-center gap-3 rounded-[14px] px-3 font-medium',
      current ? 'bg-card shadow-[0_1px_3px_#0000001a]' : 'text-muted hover:text-ink',
    ]}
    {href}
    aria-current={current ? 'page' : undefined}
  >
    <Icon name={icon} />
    <span class="flex-1">{label}</span>
    {#if count > 0}<Count value={count} />{/if}
  </a>
{/snippet}

<div class="flex w-64 flex-none flex-col gap-5 p-1">
  <header class="flex flex-none items-center gap-2.5">
    <Logo />
    <span class="flex-1 text-16 font-semibold">anarchy</span>
    <IconButton icon="search" label={t.openSearch} onclick={() => (app.searching = true)} />
    {#if app.participates}
      <span class="flex rounded-full bg-panel"><IconButton icon="squarePen" label={t.newConversation} look="outline" href="#/nova" /></span>
    {/if}
  </header>

  <button type="button" class="flex h-15 flex-none items-center gap-3 rounded-[18px] surface px-3 text-left" popovertarget={PROJECTS}>
    <IconTile icon="folder" tone="field" />
    <span class="flex min-w-0 flex-1 flex-col">
      <span class="sr-only">{t.project}</span>
      <span class="truncate leading-5 font-semibold">{workspace.project?.name ?? t.projects.open}</span>
      {#if workspace.project}<span class="truncate text-12 text-muted">{parentFolder(workspace.project.path)}</span>{/if}
    </span>
    <Icon name="chevronsUpDown" size={16} class="text-muted" />
  </button>
  <ProjectMenu {workspace} id={PROJECTS} top={144} />

  <nav class="flex flex-none flex-col gap-0.5" aria-label={t.sections}>
    {@render section('inbox', t.requests, 'requests', REQUESTS, app.requestsWaiting)}
    {@render section('users', t.agents, 'agents', AGENTS)}
    {#each sections as one (one.page)}
      {@render section(one.icon, one.label, one.page, one.href)}
    {/each}
  </nav>

  <nav class="flex min-h-0 flex-1 flex-col" aria-labelledby="conversations">
    <div class="flex h-7.5 flex-none items-center justify-between px-3">
      <h2 class="text-13 text-muted" id="conversations">{t.conversations}</h2>
      {#if app.participates && workspace.project}
        <span class="-mr-1.5 flex text-muted"><NewFolderButton projectId={workspace.project.id} size={30} iconSize={16} /></span>
      {/if}
    </div>
    <!-- Letting a conversation go outside every folder takes it out of the one it was in. -->
    <ul
      class="-m-1 flex flex-1 flex-col gap-0.5 overflow-y-auto p-1 [scrollbar-width:thin]"
      {@attach takesConversation((id) => app.moveConversation(id))}
    >
      {#if folders.length > 0}
        {#await folderList() then { default: FolderList }}<FolderList {workspace} {folders} />{/await}
      {/if}
      {#each keptIn(workspace) as conversation (conversation.id)}
        <li><ConversationLink {conversation} /></li>
      {/each}
    </ul>
  </nav>

  {#if workspace.spend}<SpendCard spend={workspace.spend} />{/if}
</div>
