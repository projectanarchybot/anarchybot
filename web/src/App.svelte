<script lang="ts">
  import { untrack } from 'svelte'
  import Conversation from './conversation/Conversation.svelte'
  import { narrow, provideApp, type App } from './lib/app.svelte'
  import MobileHome from './MobileHome.svelte'
  import NewConversation from './NewConversation.svelte'
  import Sidebar from './Sidebar.svelte'

  type Props = { app: App }
  let { app }: Props = $props()

  // svelte-ignore state_referenced_locally
  provideApp(app)

  const workspace = $derived(app.workspace)

  $effect(() => {
    const id = app.currentId
    if (id !== undefined) return untrack(() => app.open(id))
  })
</script>

<svelte:window onhashchange={() => app.followRoute()} />
<svelte:head><title>{app.current ? `${app.current.title} | anarchy` : 'anarchy'}</title></svelte:head>

{#if workspace}
  {#if narrow.current && app.route.page === 'home'}
    <MobileHome {workspace} />
  {:else}
    <div class="flex h-full gap-3 mid:p-3">
      {#if !narrow.current}<Sidebar {workspace} />{/if}
      {#if app.route.page === 'new'}
        <NewConversation {workspace} />
      {:else if app.current}
        <Conversation conversation={app.current} />
      {:else}
        <main class="flex-1 mid:rounded-[24px] mid:border mid:border-line mid:bg-panel"></main>
      {/if}
    </div>
  {/if}
{/if}
