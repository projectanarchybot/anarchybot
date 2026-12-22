<script lang="ts">
  import ActivityPill from './conversation/ActivityPill.svelte'
  import LinkPill from './conversation/LinkPill.svelte'
  import { conversationHref, useApp } from './lib/app.svelte'
  import type { Workspace } from './lib/protocol'
  import { t } from './lib/texts'
  import BadgeStack from './ui/BadgeStack.svelte'
  import Icon from './ui/Icon.svelte'
  import type { IconName } from './ui/icons'
  import Logo from './ui/Logo.svelte'
  import SpendCard from './ui/SpendCard.svelte'

  type Props = { workspace: Workspace }
  let { workspace }: Props = $props()

  const app = useApp()
  const tabs: { icon: IconName; label: string }[] = [
    { icon: 'inbox', label: t.requests },
    { icon: 'users', label: t.agents },
    { icon: 'settings', label: t.settings },
  ]
</script>

<div class="flex h-full w-full flex-col">
  <main class="flex min-h-0 flex-1 flex-col gap-3 overflow-y-auto px-4 pt-2 pb-2">
    <header class="flex h-13 flex-none items-center gap-2.5">
      <Logo />
      <h1 class="flex min-w-0 flex-1 items-center gap-2.5 text-20 font-semibold">
        <span class="truncate">{workspace.project.name}</span>
        <Icon name="chevronDown" class="text-muted" />
      </h1>
      <a href="#/nova" class="flex size-11 flex-none items-center justify-center rounded-full bg-strong text-on-strong" aria-label={t.newConversation}>
        <Icon name="squarePen" />
      </a>
    </header>

    <LinkPill />
    {#each workspace.live as { conversationId, activity } (`${conversationId} ${activity.agentId}`)}
      <ActivityPill {activity} onstop={() => app.stop(conversationId, activity.agentId)} />
    {/each}

    <ul class="flex flex-1 flex-col gap-3" aria-label={t.conversations}>
      {#each workspace.conversations as conversation (conversation.id)}
        <li>
          <a href={conversationHref(conversation.id)} class="flex h-19 items-center gap-3 rounded-[22px] border border-line bg-panel px-3.5">
            <BadgeStack agents={app.agentsOf(conversation.agentIds)} size={34} />
            <span class="flex min-w-0 flex-1 flex-col">
              <span class="truncate text-15 leading-[21px] font-semibold">{conversation.title}</span>
              <span class="truncate text-13 text-muted">{conversation.latest}</span>
            </span>
            {#if conversation.waiting > 0}
              <span class="flex h-6.5 flex-none items-center rounded-full bg-orange-soft px-2.5 text-12 font-medium text-orange-ink">
                {conversation.waiting}
              </span>
            {/if}
          </a>
        </li>
      {/each}
    </ul>

    <SpendCard spend={workspace.spend} brief />
  </main>

  <nav class="flex-none px-4 pt-2 pb-[max(12px,env(safe-area-inset-bottom))]" aria-label={t.sections}>
    <ul class="flex h-16 items-center rounded-full border border-line bg-panel px-1.5">
      <li class="flex-1">
        <a href="#/" class="tab bg-field" aria-current="page"><Icon name="messages" size={20} />{t.conversations}</a>
      </li>
      {#each tabs as tab (tab.icon)}
        <li class="flex-1">
          <button type="button" class="tab w-full text-muted" disabled><Icon name={tab.icon} size={20} />{tab.label}</button>
        </li>
      {/each}
    </ul>
  </nav>
</div>

<style>
  .tab {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 1px;
    height: 50px;
    border-radius: 25px;
    font-size: 12px;
    font-weight: 500;
    line-height: 16px;
  }
</style>
