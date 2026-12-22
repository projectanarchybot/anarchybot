<script lang="ts">
  import ConversationLink from '../folders/ConversationLink.svelte'
  import { useApp } from '../lib/app.svelte'
  import type { Workspace } from '../lib/protocol'
  import { NEW_CONVERSATION, sectionOf, SETTINGS } from '../lib/route'
  import { simpleSections } from '../lib/sections'
  import { t } from '../lib/texts'
  import AgentBadge from '../ui/AgentBadge.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import Logo from '../ui/Logo.svelte'
  import NavLink from '../ui/NavLink.svelte'

  /** The menu beside, on the screens for daily life. */
  type Props = { workspace: Workspace }
  let { workspace }: Props = $props()

  const app = useApp()
  const page = $derived(sectionOf(app.route.page))
</script>

<div class="flex w-64 flex-none flex-col gap-5 p-1">
  <header class="flex flex-none items-center gap-2.5">
    <Logo />
    <span class="flex-1 text-16 font-semibold">anarchy</span>
    <IconButton icon="search" label={t.openSearch} size={44} onclick={() => (app.searching = true)} />
  </header>

  {#if app.assistant && app.participates}
    <a class="flex h-15 flex-none items-center gap-3 rounded-full bg-strong px-3 text-15 font-semibold text-on-strong" href={NEW_CONVERSATION}>
      <AgentBadge agent={app.assistant} />
      <span class="truncate">{t.talkTo(app.assistant.name)}</span>
    </a>
  {/if}

  <nav class="flex flex-none flex-col gap-0.5" aria-label={t.sections}>
    <NavLink icon="sun" label={t.homeName} href="#/" current={page === 'home'} />
    {#each simpleSections.filter((one) => one.page !== 'settings') as one (one.page)}
      <NavLink icon={one.icon} label={one.label} href={one.href} current={page === one.page} />
    {/each}
  </nav>

  <nav class="flex min-h-0 flex-1 flex-col" aria-labelledby="conversations">
    <h2 class="flex h-7.5 flex-none items-center px-3 text-13 text-muted" id="conversations">{t.conversations}</h2>
    <ul class="-m-1 flex flex-1 flex-col gap-0.5 overflow-y-auto p-1 [scrollbar-width:thin]">
      {#each workspace.conversations as conversation (conversation.id)}
        <li><ConversationLink {conversation} /></li>
      {/each}
    </ul>
  </nav>

  <NavLink icon="settings" label={t.settings} href={SETTINGS} current={page === 'settings'} />
</div>
