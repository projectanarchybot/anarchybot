<script lang="ts">
  import { onMount, untrack } from 'svelte'
  import Conversation from './conversation/Conversation.svelte'
  import EmptyProject from './EmptyProject.svelte'
  import { narrow, provideApp, type App } from './lib/app.svelte'
  import { lazy } from './lib/lazy'
  import { t } from './lib/texts'
  import MobileHome from './MobileHome.svelte'
  import Sidebar from './Sidebar.svelte'

  type Props = { app: App }
  let { app }: Props = $props()

  // svelte-ignore state_referenced_locally
  provideApp(app)

  const workspace = $derived(app.workspace)

  // Not needed to show the first screen, so downloaded apart, once the page has nothing else to do.
  const agentsPage = lazy(() => import('./agents/AgentsPage.svelte'))
  const newConversation = lazy(() => import('./NewConversation.svelte'))
  const folderDialog = lazy(() => import('./projects/FolderDialog.svelte'))

  onMount(() => {
    const prefetch = () => void Promise.all([agentsPage(), newConversation(), folderDialog()])
    // Safari has no idle callback.
    if ('requestIdleCallback' in window) requestIdleCallback(prefetch)
    else setTimeout(prefetch, 1000)
  })

  $effect(() => {
    const id = app.currentId
    if (id !== undefined) return untrack(() => app.open(id))
  })

  const title = $derived(app.route.page === 'agents' ? t.agents : app.current?.title)
</script>

<svelte:window onhashchange={() => app.followRoute()} />
<svelte:head><title>{title ? `${title} | anarchy` : 'anarchy'}</title></svelte:head>

{#snippet agents(shown: NonNullable<typeof workspace>)}
  {#await agentsPage() then { default: AgentsPage }}<AgentsPage workspace={shown} />{/await}
{/snippet}

{#if workspace}
  {#if narrow.current && app.route.page === 'home'}
    <MobileHome {workspace} />
  {:else}
    <div class="flex h-full gap-3 mid:p-3">
      {#if !narrow.current}<Sidebar {workspace} />{/if}
      {#if app.route.page === 'agents'}
        {@render agents(workspace)}
      {:else if app.current}
        <Conversation conversation={app.current} />
      {:else if workspace.project && workspace.conversations.length === 0}
        <EmptyProject workspace={{ ...workspace, project: workspace.project }} />
      {:else}
        <main class="flex-1 mid:rounded-[24px] mid:surface"></main>
      {/if}
    </div>
  {/if}

  {#if app.composing}
    {#await newConversation() then { default: NewConversation }}<NewConversation {workspace} />{/await}
  {/if}
  {#if app.openingFolder}
    {#await folderDialog() then { default: FolderDialog }}<FolderDialog {workspace} />{/await}
  {/if}
{/if}
