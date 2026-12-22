<script lang="ts">
  import { useApp } from './lib/app.svelte'
  import { parentFolder } from './lib/folders'
  import type { Workspace } from './lib/protocol'
  import { AGENTS, conversationHref } from './lib/route'
  import { t } from './lib/texts'
  import ProjectMenu from './projects/ProjectMenu.svelte'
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
</script>

<!-- A screen that does not exist yet keeps its way closed, not broken. -->
{#snippet section(icon: IconName, label: string, count = 0, href?: string)}
  {const current = $derived(href !== undefined && app.route.page === 'agents')}
  <!-- svelte-ignore a11y_no_static_element_interactions (it is always a real link or a real button) -->
  <svelte:element
    this={href ? 'a' : 'button'}
    class={[
      'flex h-10.5 w-full items-center gap-3 rounded-[14px] px-3 text-left font-medium',
      current ? 'bg-card shadow-[0_1px_3px_#0000001a]' : ['text-muted', href && 'hover:text-ink'],
    ]}
    {href}
    type={href ? undefined : 'button'}
    disabled={href ? undefined : true}
    aria-current={current ? 'page' : undefined}
  >
    <Icon name={icon} />
    <span class="flex-1">{label}</span>
    {#if count > 0}
      <span class="flex h-5.5 min-w-5.5 items-center justify-center rounded-full bg-orange-soft px-1.5 text-12 font-semibold text-orange-ink">
        {count}
      </span>
    {/if}
  </svelte:element>
{/snippet}

<div class="flex w-64 flex-none flex-col gap-5 p-1">
  <header class="flex flex-none items-center gap-2.5">
    <Logo />
    <span class="flex-1 text-16 font-semibold">anarchy</span>
    <span class="flex rounded-full bg-panel"><IconButton icon="squarePen" label={t.newConversation} look="outline" href="#/nova" /></span>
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
    {@render section('inbox', t.requests, app.requestsWaiting)}
    {@render section('users', t.agents, 0, AGENTS)}
    {@render section('settings', t.settings)}
  </nav>

  <nav class="flex min-h-0 flex-1 flex-col" aria-labelledby="conversations">
    <h2 class="flex h-7.5 flex-none items-center px-3 text-13 text-muted" id="conversations">{t.conversations}</h2>
    <ul class="-m-1 flex flex-col gap-0.5 overflow-y-auto p-1 [scrollbar-width:thin]">
      {#each workspace.conversations as conversation (conversation.id)}
        {const current = $derived(conversation.id === app.currentId)}
        <li>
          <a
            href={conversationHref(conversation.id)}
            class={[
              'flex h-10.5 items-center gap-2.5 rounded-[14px] px-3',
              current ? 'bg-card font-medium shadow-[0_1px_3px_#0000001a]' : 'text-muted hover:text-ink',
            ]}
            aria-current={current ? 'page' : undefined}
          >
            <span class="min-w-0 flex-1 truncate">{conversation.title}</span>
            {#if conversation.waiting}
              <span class="size-2 flex-none rounded-full bg-orange"><span class="sr-only">{t.waitingForYou}</span></span>
            {/if}
          </a>
        </li>
      {/each}
    </ul>
  </nav>

  {#if workspace.spend}<SpendCard spend={workspace.spend} />{/if}
</div>
