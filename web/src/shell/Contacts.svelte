<script module lang="ts">
  import { later, lazy } from '../lib/lazy'

  // Only for who keeps folders.
  const botFolders = later(() => import('./BotFolders.svelte'))
  const folderList = later(() => import('../folders/FolderList.svelte'))
  const folderCards = later(() => import('../folders/FolderCards.svelte'))
  // Only for who turned the advanced mode on.
  const projectMenu = lazy(() => import('../projects/ProjectMenu.svelte'))
  const spendCard = lazy(() => import('../ui/SpendCard.svelte'))
  // What is done to several bots, and the way back of those out of the list.
  const listMore = later(() => import('../care/ListMore.svelte'))
  const keptAway = lazy(() => import('../care/KeptAway.svelte'))
</script>

<script lang="ts">
  import LinkPill from '../conversation/LinkPill.svelte'
  import ConversationLink from '../folders/ConversationLink.svelte'
  import { takesConversation } from '../folders/drag'
  import { foldersOf, keptIn } from '../folders/folders'
  import NewGroupButton from '../folders/NewGroupButton.svelte'
  import { narrow, useApp } from '../lib/app.svelte'
  import { choosable } from '../lib/agents'
  import { inOrder, shelvesOf } from '../lib/arranged'
  import type { Workspace } from '../lib/protocol'
  import { newAgentHref, NEW_CONVERSATION } from '../lib/route'
  import { t } from '../lib/texts'
  import Icon from '../ui/Icon.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import { arrange } from './arrange'
  import BotRow from './BotRow.svelte'
  import GroupContact from './GroupContact.svelte'
  import Tabs from './Tabs.svelte'

  type Props = { workspace: Workspace }
  let { workspace }: Props = $props()

  const app = useApp()
  const folders = $derived(foldersOf(workspace))
  // The assistant first, then as the person put them.
  const bots = $derived(
    inOrder(choosable(workspace.agents).filter((one) => !app.order.hidden?.includes(one.id)), (one) => one.id, app.order.bots.map((one) => one.id)).toSorted(
      (a, b) => Number(b.id === app.assistantId) - Number(a.id === app.assistantId),
    ),
  )
  /**
   * The folders the person keeps a bot of the list in, with their bots, and the bots in none. The
   * main one stays on top whatever folder holds it.
   */
  const kept = $derived.by(() => {
    const of = shelvesOf(app.order)
    const shelves = folders
      .map((folder) => ({ folder, bots: bots.filter((one) => of.get(one.id) === folder.id) }))
      .filter((shelf) => shelf.bots.length > 0)
    const shelved = new Set(shelves.flatMap((shelf) => shelf.bots))
    return { shelves, loose: bots.filter((one) => one.id === app.assistantId || !shelved.has(one)) }
  })
  const pinned = $derived(new Set([...app.order.bots.filter((one) => one.pinned).map((one) => one.id), ...app.order.groups]))
  const loose = $derived(keptIn(workspace))
  const away = $derived(Boolean(app.order.hidden?.length) || workspace.agents.some((one) => one.retired))
  const groups = $derived(inOrder(loose.filter((one) => one.agentIds.length > 1), (one) => one.id, app.order.groups))
  /** The subjects of one bot that touching it does not open. */
  const older = $derived.by(() => {
    const latest = new Set(bots.map((bot) => workspace.conversations.find((one) => one.agentIds.length === 1 && one.agentIds[0] === bot.id)?.id))
    return loose.filter((one) => one.agentIds.length <= 1 && !latest.has(one.id))
  })
</script>

{#snippet heading(title: string, id: string)}
  <h2 class="flex-1 text-13 font-medium text-muted" {id}>{title}</h2>
{/snippet}

<div class={['flex min-h-0 flex-col', narrow.current ? 'h-full w-full' : 'w-69 flex-none']}>
  <svelte:element
    this={narrow.current ? 'main' : 'div'}
    class="flex min-h-0 flex-1 flex-col gap-2 py-1 max-mid:overflow-y-auto max-mid:px-3 max-mid:pt-2"
  >
    {#if narrow.current}
      <h1 class="flex-none px-1 text-28 font-semibold">{t.conversations}</h1>
      <LinkPill />
    {/if}
    <button
      type="button"
      class="flex h-11 flex-none items-center gap-2.5 rounded-full surface px-3.5 text-left text-muted"
      onclick={() => (app.searching = true)}
    >
      <Icon name="search" size={17} />{t.openSearch}
    </button>
    {#if app.advanced}
      {#await projectMenu()}
        <div class="h-13 flex-none rounded-[18px] surface"></div>
      {:then { default: ProjectMenu }}
        <ProjectMenu {workspace} />
      {/await}
    {/if}

    <!-- Letting a conversation go outside every folder takes it out of the one it was in. -->
    <nav
      class="-m-1 flex flex-col gap-0.5 p-1 [scrollbar-width:thin] mid:min-h-0 mid:flex-1 mid:overflow-y-auto"
      aria-label={t.conversations}
      {@attach takesConversation((id) => app.moveConversation(id))}
    >
      <div class="flex h-9 flex-none items-center px-2.5">
        {@render heading(t.yourBots, 'bots')}
        {#if app.participates}
          {#await listMore() then { default: ListMore }}<ListMore {workspace} />{/await}
        {/if}
        {#if app.participates}<IconButton icon="plus" label={t.createBot} size={32} iconSize={17} href={newAgentHref()} />{/if}
      </div>
      <!-- A bot let go here comes out of its folder. -->
      <ul class="flex flex-none flex-col gap-0.5" aria-labelledby="bots" data-folder="">
        {#each kept.loose as agent (agent.id)}
          <BotRow {workspace} {agent} pinned={pinned.has(agent.id)} />
        {:else}
          {#if bots.length === 0}<li class="px-2.5 py-1 text-13 text-muted">{t.noBots}</li>{/if}
        {/each}
      </ul>
      {#if kept.shelves.length > 0}
        {#await botFolders() then { default: BotFolders }}<BotFolders {workspace} shelves={kept.shelves} {pinned} />{/await}
      {/if}

      {#if away}
        {#await keptAway() then { default: KeptAway }}<KeptAway {workspace} />{/await}
      {/if}

      <div class="flex h-9 flex-none items-center px-2.5">
        {@render heading(t.groupsTitle, 'groups')}
        {#if app.participates && workspace.project}
          <NewGroupButton projectId={workspace.project.id} />
        {:else if app.participates}
          <IconButton icon="plus" label={t.newConversation} size={32} iconSize={17} href={NEW_CONVERSATION} />
        {/if}
      </div>
      <ul class="flex flex-none flex-col gap-0.5" aria-labelledby="groups">
        {#each groups as conversation (conversation.id)}
          <li class="relative flex flex-col gap-0.5" data-arrange={conversation.id} data-pinned={pinned.has(conversation.id) ? '' : undefined}>
            <GroupContact {conversation} pinned={pinned.has(conversation.id)} />
            {#await arrange() then { default: Arrange }}<Arrange kind="group" id={conversation.id} name={conversation.title} conversationId={conversation.id} />{/await}
          </li>
        {/each}
      </ul>

      {#if folders.length > 0}
        <ul class={['flex flex-none flex-col', narrow.current ? 'gap-3' : 'gap-0.5']}>
          {#if narrow.current}
            {#await folderCards() then { default: FolderCards }}<FolderCards {workspace} {folders} />{/await}
          {:else}
            {#await folderList() then { default: FolderList }}<FolderList {workspace} {folders} />{/await}
          {/if}
        </ul>
      {/if}

      {#if older.length > 0}
        <div class="flex h-9 flex-none items-center px-2.5">{@render heading(t.olderSubjects, 'older')}</div>
        <ul class="flex flex-none flex-col gap-0.5" aria-labelledby="older">
          {#each older as conversation (conversation.id)}
            <li><ConversationLink {conversation} /></li>
          {/each}
        </ul>
      {/if}
    </nav>

    {#if app.advanced && workspace.spend}
      {#await spendCard() then { default: SpendCard }}<SpendCard spend={workspace.spend} brief={narrow.current} />{/await}
    {/if}
  </svelte:element>
  {#if narrow.current}<Tabs />{/if}
</div>
