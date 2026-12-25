<script module lang="ts">
  import { later, lazy } from '../lib/lazy'

  // Only for who keeps folders.
  const botFolders = later(() => import('./BotFolders.svelte'))
  const folderList = later(() => import('../folders/FolderList.svelte'))
  const folderCards = later(() => import('../folders/FolderCards.svelte'))
  // What is done to several bots, and the way back of those out of the list.
  const listMore = later(() => import('../care/ListMore.svelte'))
  const keptAway = lazy(() => import('../care/KeptAway.svelte'))
</script>

<script lang="ts">
  import ConversationLink from '../folders/ConversationLink.svelte'
  import { takesConversation } from '../folders/drag'
  import { foldersOf, keptIn } from '../folders/folders'
  import NewGroupButton from '../folders/NewGroupButton.svelte'
  import { narrow, useApp } from '../lib/app.svelte'
  import { inOrder, listedBots, shelvesOf } from '../lib/arranged'
  import type { Workspace } from '../lib/protocol'
  import { newAgentHref, NEW_CONVERSATION } from '../lib/route'
  import { t } from '../lib/texts'
  import IconButton from '../ui/IconButton.svelte'
  import { arrange } from './arrange'
  import BotRow from './BotRow.svelte'
  import GroupContact from './GroupContact.svelte'

  type Props = { workspace: Workspace }
  let { workspace }: Props = $props()

  const app = useApp()
  const folders = $derived(foldersOf(workspace))
  const bots = $derived(listedBots(workspace.agents, app.order, app.assistantId))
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
  /** The conversations of several bots, which the screen calls channels. */
  const channels = $derived(inOrder(loose.filter((one) => one.agentIds.length > 1), (one) => one.id, app.order.groups))
  /** The subjects of one bot that touching it does not open. */
  const older = $derived.by(() => {
    const latest = new Set(bots.map((bot) => workspace.conversations.find((one) => one.agentIds.length === 1 && one.agentIds[0] === bot.id)?.id))
    return loose.filter((one) => one.agentIds.length <= 1 && !latest.has(one.id))
  })
</script>

{#snippet heading(title: string, id: string)}
  <h2 class="min-w-0 flex-1 truncate text-13 font-medium text-muted" {id}>{title}</h2>
{/snippet}

<!-- Letting a conversation go outside every folder takes it out of the one it was in. -->
<nav class="flex flex-none flex-col gap-0.5" aria-label={t.conversations} {@attach takesConversation((id) => app.moveConversation(id))}>
  <div class="flex min-h-8 flex-none items-center gap-0.5 pr-1 pl-3">
    {@render heading(t.groupsTitle, 'channels')}
    {#if app.participates && workspace.project}
      <NewGroupButton projectId={workspace.project.id} />
    {:else if app.participates}
      <IconButton icon="plus" label={t.newConversation} size={32} iconSize={16} href={NEW_CONVERSATION} />
    {/if}
  </div>
  <ul class="flex flex-none flex-col" aria-labelledby="channels">
    {#each channels as conversation (conversation.id)}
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

  <div class="mt-2 flex min-h-8 flex-none items-center gap-0.5 pr-1 pl-3">
    <!-- The heading is short, and the list says whose they are. -->
    {@render heading(t.apps.agentes, 'bots')}
    {#if app.participates}
      {#await listMore() then { default: ListMore }}<ListMore {workspace} />{/await}
      <IconButton icon="plus" label={t.createBot} size={32} iconSize={16} href={newAgentHref()} />
    {/if}
  </div>
  <!-- A bot let go here comes out of its folder. -->
  <ul class="flex flex-none flex-col" aria-label={t.yourBots} data-folder="">
    {#each kept.loose as agent (agent.id)}
      <BotRow {workspace} {agent} pinned={pinned.has(agent.id)} />
    {:else}
      {#if bots.length === 0}<li class="px-3 py-1 text-13 text-muted">{t.noBots}</li>{/if}
    {/each}
  </ul>
  {#if kept.shelves.length > 0}
    {#await botFolders() then { default: BotFolders }}<BotFolders {workspace} shelves={kept.shelves} {pinned} />{/await}
  {/if}

  {#if away}
    {#await keptAway() then { default: KeptAway }}<KeptAway {workspace} />{/await}
  {/if}

  {#if older.length > 0}
    <div class="mt-2 flex min-h-8 flex-none items-center pl-3">{@render heading(t.olderSubjects, 'older')}</div>
    <ul class="flex flex-none flex-col gap-0.5" aria-labelledby="older">
      {#each older as conversation (conversation.id)}
        <li><ConversationLink {conversation} /></li>
      {/each}
    </ul>
  {/if}
</nav>
