<script lang="ts">
  import { conversationHref, useApp } from './lib/app.svelte'
  import type { Workspace } from './lib/protocol'
  import { t } from './lib/texts'
  import Icon from './ui/Icon.svelte'
  import type { IconName } from './ui/icons'
  import Logo from './ui/Logo.svelte'
  import SpendCard from './ui/SpendCard.svelte'

  type Props = { workspace: Workspace }
  let { workspace }: Props = $props()

  const app = useApp()
</script>

<!-- These screens come next. Until then the way to them is closed, not broken. -->
{#snippet section(icon: IconName, label: string, count = 0)}
  <button type="button" class="flex h-10.5 w-full items-center gap-3 rounded-[14px] px-3 text-left font-medium text-muted" disabled>
    <Icon name={icon} />
    <span class="flex-1">{label}</span>
    {#if count > 0}
      <span class="flex h-5.5 min-w-5.5 items-center justify-center rounded-full bg-orange-soft px-1.5 text-12 font-semibold text-orange-ink">
        {count}
      </span>
    {/if}
  </button>
{/snippet}

<div class="flex w-64 flex-none flex-col gap-5 p-1">
  <header class="flex flex-none items-center gap-2.5">
    <Logo />
    <span class="flex-1 text-16 font-semibold">anarchy</span>
    <a
      href="#/nova"
      class="flex size-10 items-center justify-center rounded-full border border-line bg-panel"
      aria-label={t.newConversation}
      title={t.newConversation}
    >
      <Icon name="squarePen" />
    </a>
  </header>

  <button type="button" class="flex h-15 flex-none items-center gap-3 rounded-[18px] border border-line bg-panel px-3 text-left" disabled>
    <span class="flex size-9 flex-none items-center justify-center rounded-xl bg-field"><Icon name="folder" /></span>
    <span class="flex min-w-0 flex-1 flex-col">
      <span class="sr-only">{t.project}</span>
      <span class="truncate leading-5 font-semibold">{workspace.project.name}</span>
      <span class="truncate text-12 text-muted">{workspace.project.path}</span>
    </span>
    <Icon name="chevronsUpDown" size={16} class="text-muted" />
  </button>

  <nav class="flex flex-none flex-col gap-0.5" aria-label={t.sections}>
    {@render section('inbox', t.requests, app.requestsWaiting)}
    {@render section('users', t.agents)}
    {@render section('settings', t.settings)}
  </nav>

  <nav class="flex min-h-0 flex-1 flex-col" aria-labelledby="conversations">
    <h2 class="flex h-7.5 flex-none items-center px-3 text-13 text-muted" id="conversations">{t.conversations}</h2>
    <ul class="-m-1 flex flex-col gap-0.5 overflow-y-auto p-1 [scrollbar-width:thin]">
      {#each workspace.conversations as conversation (conversation.id)}
        {@const current = conversation.id === app.currentId}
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
            {#if conversation.waiting > 0}
              <span class="size-2 flex-none rounded-full bg-orange"><span class="sr-only">{t.waitingForYou}</span></span>
            {/if}
          </a>
        </li>
      {/each}
    </ul>
  </nav>

  <SpendCard spend={workspace.spend} />
</div>
