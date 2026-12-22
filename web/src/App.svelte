<script lang="ts">
  import { onMount, untrack } from 'svelte'
  import Conversation from './conversation/Conversation.svelte'
  import EmptyProject from './EmptyProject.svelte'
  import LinkPill from './conversation/LinkPill.svelte'
  import { choosable } from './lib/agents'
  import { narrow, provideApp, type App } from './lib/app.svelte'
  import { lazy } from './lib/lazy'
  import { t } from './lib/texts'
  import MobileHome from './MobileHome.svelte'
  import Sidebar from './Sidebar.svelte'
  import Logo from './ui/Logo.svelte'

  type Props = { app: App }
  let { app }: Props = $props()

  // svelte-ignore state_referenced_locally
  provideApp(app)

  const workspace = $derived(app.workspace)

  // Only for who is not in yet, so it weighs nothing on who is.
  const entering = lazy(() => import('./entering/Entering.svelte'))
  // Only until the three choices are made.
  const firstSteps = lazy(() => import('./first/FirstSteps.svelte'))

  // Not needed to show the first screen, so downloaded apart, once the page has nothing else to do.
  const agentsPage = lazy(() => import('./agents/AgentsPage.svelte'))
  const requestsPage = lazy(() => import('./requests/RequestsPage.svelte'))
  const routinesPage = lazy(() => import('./routines/RoutinesPage.svelte'))
  const settingsPage = lazy(() => import('./settings/SettingsPage.svelte'))
  const newConversation = lazy(() => import('./NewConversation.svelte'))
  const folderDialog = lazy(() => import('./projects/FolderDialog.svelte'))

  onMount(() => {
    const prefetch = () => void Promise.all([agentsPage(), requestsPage(), routinesPage(), settingsPage(), newConversation(), folderDialog()])
    // Safari has no idle callback.
    if ('requestIdleCallback' in window) requestIdleCallback(prefetch)
    else setTimeout(prefetch, 1000)
  })

  // Which programs have an account is only told when asked.
  const arrived = $derived(app.workspace !== undefined)
  $effect(() => {
    if (arrived) untrack(() => void app.change({ type: 'settings' }).catch(() => {}))
  })

  /** Home is where the choices still to be made are asked for. The other pages stay reachable. */
  const starting = $derived(
    app.route.page === 'home' &&
      workspace !== undefined &&
      (!workspace.project ||
        choosable(workspace.agents).length === 0 ||
        app.settings?.engines.every((engine) => !engine.account) === true),
  )

  $effect(() => {
    const id = app.currentId
    if (id !== undefined) return untrack(() => app.open(id))
  })

  const PAGE_NAMES = { agents: t.agents, routines: t.routines.title, requests: t.requests, settings: t.settings }
  const title = $derived(app.route.page in PAGE_NAMES ? PAGE_NAMES[app.route.page as keyof typeof PAGE_NAMES] : app.current?.title)
</script>

<svelte:window onhashchange={() => app.followRoute()} />
<svelte:head><title>{title ? `${title} | anarchy` : 'anarchy'}</title></svelte:head>

{#snippet requests(shown: NonNullable<typeof workspace>)}
  {#await requestsPage() then { default: RequestsPage }}<RequestsPage workspace={shown} />{/await}
{/snippet}

{#snippet routines(shown: NonNullable<typeof workspace>)}
  {#await routinesPage() then { default: RoutinesPage }}<RoutinesPage workspace={shown} />{/await}
{/snippet}

{#snippet settings(shown: NonNullable<typeof workspace>)}
  {#await settingsPage() then { default: SettingsPage }}<SettingsPage workspace={shown} />{/await}
{/snippet}

{#snippet agents(shown: NonNullable<typeof workspace>)}
  {#await agentsPage() then { default: AgentsPage }}<AgentsPage workspace={shown} />{/await}
{/snippet}

{#if app.link.state === 'signedOut'}
  {const expired = $derived(app.link.expired)}
  {#await entering() then { default: Entering }}<Entering {expired} />{/await}
{:else if workspace}
  {#if starting}
    {#await firstSteps() then { default: FirstSteps }}<FirstSteps {workspace} />{/await}
  {:else if narrow.current && app.route.page === 'home'}
    <MobileHome {workspace} />
  {:else}
    <div class="flex h-full gap-3 mid:p-3">
      {#if !narrow.current}<Sidebar {workspace} />{/if}
      {#if app.route.page === 'agents'}
        {@render agents(workspace)}
      {:else if app.route.page === 'routines'}
        {@render routines(workspace)}
      {:else if app.route.page === 'requests'}
        {@render requests(workspace)}
      {:else if app.route.page === 'settings'}
        {@render settings(workspace)}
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
{:else if app.link.state === 'offline'}
  <!-- Nothing to show yet, and the connection keeps being tried. -->
  <main class="m-auto flex h-full w-full max-w-80 flex-col items-center justify-center gap-4 p-4 text-center">
    <Logo />
    <h1 class="text-18 font-semibold">{t.unreachable}</h1>
    <p class="text-muted">{t.checkProgram}</p>
    <div class="w-full text-left"><LinkPill /></div>
  </main>
{/if}
