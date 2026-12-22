<script lang="ts">
  import ActivityPill from './conversation/ActivityPill.svelte'
  import LinkPill from './conversation/LinkPill.svelte'
  import { useApp } from './lib/app.svelte'
  import type { Workspace } from './lib/protocol'
  import { conversationHref } from './lib/route'
  import { t } from './lib/texts'
  import ProjectMenu from './projects/ProjectMenu.svelte'
  import Tabs from './Tabs.svelte'
  import BadgeStack from './ui/BadgeStack.svelte'
  import Icon from './ui/Icon.svelte'
  import IconButton from './ui/IconButton.svelte'
  import Logo from './ui/Logo.svelte'
  import SpendCard from './ui/SpendCard.svelte'
  import Tag from './ui/Tag.svelte'

  type Props = { workspace: Workspace }
  let { workspace }: Props = $props()

  const app = useApp()
  const PROJECTS = 'projects'
</script>

<div class="flex h-full w-full flex-col">
  <main class="flex min-h-0 flex-1 flex-col gap-3 overflow-y-auto px-4 pt-2 pb-2">
    <header class="flex h-13 flex-none items-center gap-2.5">
      <Logo />
      <h1 class="flex min-w-0 flex-1">
        <button type="button" class="flex h-11 min-w-0 items-center gap-2.5 text-20 font-semibold" popovertarget={PROJECTS}>
          <span class="truncate">{workspace.project?.name ?? t.projects.open}</span>
          <Icon name="chevronDown" class="text-muted" />
        </button>
      </h1>
      <ProjectMenu {workspace} id={PROJECTS} top={60} />
      <IconButton icon="search" label={t.openSearch} size={44} onclick={() => (app.searching = true)} />
      {#if app.participates}<IconButton icon="squarePen" label={t.newConversation} look="strong" size={44} href="#/nova" />{/if}
    </header>

    <LinkPill />
    {#each workspace.live as { conversationId, activity } (`${conversationId} ${activity.agentId}`)}
      <ActivityPill {activity} onstop={app.participates ? () => app.stop(conversationId, activity.agentId) : undefined} />
    {/each}

    <ul class="flex flex-1 flex-col gap-3" aria-label={t.conversations}>
      {#each workspace.conversations as conversation (conversation.id)}
        <li>
          <a href={conversationHref(conversation.id)} class="flex h-19 items-center gap-3 rounded-[22px] surface px-3.5">
            <BadgeStack agents={app.agentsOf(conversation.agentIds)} size={34} />
            <span class="flex min-w-0 flex-1 flex-col">
              <span class="truncate text-15 leading-[21px] font-semibold">{conversation.title}</span>
              <span class="truncate text-13 text-muted">{conversation.latest}</span>
            </span>
            {#if conversation.waiting}
              <Tag tone="orange">{conversation.waiting} <span class="sr-only">{t.waitingForYou}</span></Tag>
            {/if}
          </a>
        </li>
      {/each}
    </ul>

    {#if workspace.spend}<SpendCard spend={workspace.spend} brief />{/if}
  </main>

  <Tabs />
</div>
