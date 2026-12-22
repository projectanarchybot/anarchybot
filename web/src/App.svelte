<script lang="ts">
  import { untrack } from 'svelte'
  import ActivityPill from './conversation/ActivityPill.svelte'
  import Conversation from './conversation/Conversation.svelte'
  import EmptyProject from './EmptyProject.svelte'
  import LinkPill from './conversation/LinkPill.svelte'
  import { choosable } from './lib/agents'
  import { narrow, provideApp, type App } from './lib/app.svelte'
  import { refuseStrayFiles } from './lib/files'
  import { fetchRest, later, lazy } from './lib/lazy'
  import { panelPart } from './panels/load'
  import type { Route } from './lib/route'
  import { t } from './lib/texts'
  import MobileHome from './MobileHome.svelte'
  import { sectionsFor } from './lib/sections'
  import Sidebar from './Sidebar.svelte'
  import Logo from './ui/Logo.svelte'

  type Props = { app: App }
  let { app }: Props = $props()

  // svelte-ignore state_referenced_locally
  provideApp(app)

  const workspace = $derived(app.workspace)

  // Only for who is not in yet, so it weighs nothing on who is.
  const entering = lazy(() => import('./entering/Entering.svelte'))
  const join = lazy(() => import('./entering/Join.svelte'))
  // Only until the three choices are made.
  const firstSteps = lazy(() => import('./first/FirstSteps.svelte'))

  // Not needed to show the first screen.
  const agentsPage = later(() => import('./agents/AgentsPage.svelte'), true)
  const skillsPage = later(() => import('./skills/SkillsPage.svelte'), true)
  const requestsPage = later(() => import('./requests/RequestsPage.svelte'), true)
  const routinesPage = later(() => import('./routines/RoutinesPage.svelte'))
  const flowsPage = later(() => import('./flows/FlowsPage.svelte'), true)
  const memoryPage = later(() => import('./memory/MemoryPage.svelte'))
  const settingsPage = later(() => import('./settings/SettingsPage.svelte'), true)
  const usagePage = later(() => import('./usage/UsagePage.svelte'), true)
  const morePage = later(() => import('./MorePage.svelte'))
  const browserPage = later(() => import('./browser/BrowserPage.svelte'), true)
  const search = later(() => import('./search/Search.svelte'))
  const openFolder = later(() => import('./folders/FolderPage.svelte'), true)
  // The screens for daily life, which who sees everything does not download.
  const simpleSettings = lazy(() => import('./simple/settings/Settings.svelte'))
  const welcome = lazy(() => import('./simple/welcome/Welcome.svelte'))
  const today = lazy(() => import('./simple/Today.svelte'))
  const menu = lazy(() => import('./simple/Menu.svelte'))

  const newConversation = later(() => import('./NewConversation.svelte'))
  const folderDialog = later(() => import('./projects/FolderDialog.svelte'), true)
  const assembleDialog = later(() => import('./team/AssembleDialog.svelte'), true)

  // Which programs have an account is only told when asked.
  const arrived = $derived(app.workspace !== undefined)
  $effect(() => {
    if (!arrived) return
    untrack(() => {
      fetchRest(!app.simple)
      void app.change({ type: 'settings' }).catch(() => {})
    })
  })

  /** Home is where the choices still to be made are asked for. The other pages stay reachable. */
  const starting = $derived(
    !app.simple &&
      app.route.page === 'home' &&
      workspace !== undefined &&
      app.owns &&
      (!workspace.project ||
        choosable(workspace.agents).length === 0 ||
        app.settings?.engines.every((engine) => !engine.account) === true),
  )

  /** The first use of the simple screens goes on until there is an assistant. */
  const welcoming = $derived(app.route.page === 'home' && app.simple && app.owns && !app.assistant)

  $effect(() => {
    const id = app.currentId
    if (id !== undefined) return untrack(() => app.open(id))
  })

  let visible = $state(document.visibilityState === 'visible')
  $effect(() => app.watching(visible ? app.currentId : undefined))

  const PAGE_NAMES: Partial<Record<Route['page'], string>> = {
    flows: t.flowsTitle,
    agents: t.agents,
    skills: 'Skills',
    requests: t.requests,
    more: t.more,
    conversations: t.conversations,
  }
  const title = $derived(
    sectionsFor(app.simple).find((section) => section.page === app.route.page)?.label ??
      PAGE_NAMES[app.route.page] ??
      app.current?.title,
  )

  function shortcut(event: KeyboardEvent) {
    if (event.key.toLowerCase() !== 'k' || !(event.ctrlKey || event.metaKey) || event.altKey || event.shiftKey) return
    // Where there is nothing to search yet, the browser keeps the keys.
    if (!workspace || starting || welcoming || app.link.state === 'signedOut') return
    event.preventDefault()
    app.searching = !app.searching
  }
</script>

<svelte:window
  onhashchange={() => app.followRoute()}
  onkeydown={shortcut}
  ondragover={refuseStrayFiles}
  ondrop={refuseStrayFiles}
/>
<svelte:document onvisibilitychange={() => (visible = document.visibilityState === 'visible')} />
<svelte:head><title>{title ? `${title} | anarchy` : 'anarchy'}</title></svelte:head>

{#snippet home(shown: NonNullable<typeof workspace>)}
  {#await today() then { default: Today }}<Today workspace={shown} />{/await}
{/snippet}

{#snippet requests(shown: NonNullable<typeof workspace>)}
  {#await requestsPage() then { default: RequestsPage }}<RequestsPage workspace={shown} />{/await}
{/snippet}

{#snippet routines(shown: NonNullable<typeof workspace>)}
  {#await routinesPage() then { default: RoutinesPage }}<RoutinesPage workspace={shown} />{/await}
{/snippet}

{#snippet flows(shown: NonNullable<typeof workspace>)}
  {#await flowsPage() then { default: FlowsPage }}<FlowsPage workspace={shown} />{/await}
{/snippet}

{#snippet memory(shown: NonNullable<typeof workspace>)}
  {#await memoryPage() then { default: MemoryPage }}<MemoryPage workspace={shown} />{/await}
{/snippet}

{#snippet settings(shown: NonNullable<typeof workspace>)}
  {#if app.simple}
    {#await simpleSettings() then { default: Settings }}<Settings workspace={shown} />{/await}
  {:else}
    {#await settingsPage() then { default: SettingsPage }}<SettingsPage workspace={shown} />{/await}
  {/if}
{/snippet}

{#snippet usage(shown: NonNullable<typeof workspace>)}
  {#await usagePage() then { default: UsagePage }}<UsagePage workspace={shown} />{/await}
{/snippet}

{#snippet more(shown: NonNullable<typeof workspace>)}
  {#await morePage() then { default: MorePage }}<MorePage workspace={shown} />{/await}
{/snippet}

{#snippet skills(shown: NonNullable<typeof workspace>)}
  {#await skillsPage() then { default: SkillsPage }}<SkillsPage workspace={shown} />{/await}
{/snippet}

{#snippet agents(shown: NonNullable<typeof workspace>)}
  {#await agentsPage() then { default: AgentsPage }}<AgentsPage workspace={shown} />{/await}
{/snippet}

{#if app.invitation !== undefined && (app.link.state === 'signedOut' || workspace)}
  {const token = $derived(app.invitation)}
  {#await join() then { default: Join }}<Join {token} inside={app.link.state !== 'signedOut'} />{/await}
{/if}

{#if app.link.state === 'signedOut'}
  {#if app.invitation === undefined}
  {const expired = $derived(app.link.expired)}
    {#await entering() then { default: Entering }}<Entering {expired} />{/await}
  {/if}
{:else if workspace}
  {#if welcoming}
    {#await welcome() then { default: Welcome }}<Welcome />{/await}
  {:else if starting}
    {#await firstSteps() then { default: FirstSteps }}<FirstSteps {workspace} />{/await}
  {:else if narrow.current && app.route.page === (app.simple ? 'conversations' : 'home')}
    <MobileHome {workspace} />
  {:else}
    <div class="flex h-full gap-3 mid:p-3">
      {#if !narrow.current}
        {#if app.simple}
          {#await menu() then { default: Menu }}<Menu {workspace} />{/await}
        {:else}
          <Sidebar {workspace} />
        {/if}
      {/if}
      {#if app.simple && app.route.page === 'home'}
        {@render home(workspace)}
      {:else if app.route.page === 'agents'}
        {@render agents(workspace)}
      {:else if app.route.page === 'skills'}
        {@render skills(workspace)}
      {:else if app.route.page === 'routines'}
        {@render routines(workspace)}
      {:else if app.route.page === 'flows'}
        {@render flows(workspace)}
      {:else if app.route.page === 'memory'}
        {@render memory(workspace)}
      {:else if app.route.page === 'folder' && narrow.current}
        {#await openFolder() then { default: FolderPage }}<FolderPage {workspace} id={app.route.id} />{/await}
      {:else if app.route.page === 'requests'}
        {@render requests(workspace)}
      {:else if app.route.page === 'settings'}
        {@render settings(workspace)}
      {:else if app.route.page === 'usage'}
        {@render usage(workspace)}
      {:else if app.route.page === 'more'}
        {@render more(workspace)}
      {:else if app.route.page === 'panel'}
        <main class="flex min-h-0 min-w-0 flex-1 flex-col">
          {#await panelPart() then { default: Panel }}<Panel name={app.route.name} />{/await}
        </main>
      {:else if app.route.page === 'browser'}
        {#if app.current}
          {#await browserPage() then { default: BrowserPage }}
            {#key app.current}<BrowserPage conversation={app.current} Pill={ActivityPill} />{/key}
          {/await}
        {/if}
      {:else if app.current}
        <Conversation conversation={app.current} />
      {:else if workspace.project && workspace.conversations.length === 0 && app.participates}
        <EmptyProject workspace={{ ...workspace, project: workspace.project }} />
      {:else}
        <main class="flex-1 mid:rounded-[24px] mid:surface"></main>
      {/if}
    </div>
  {/if}

  {#if app.composing && app.participates}
    {#await newConversation() then { default: NewConversation }}<NewConversation {workspace} />{/await}
  {/if}
  {#if app.searching}
    {#await search() then { default: Search }}<Search />{/await}
  {/if}
  {#if app.assembling}
    {#await assembleDialog() then { default: AssembleDialog }}<AssembleDialog {workspace} />{/await}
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
