<script lang="ts">
  import { untrack } from 'svelte'
  import LinkPill from './conversation/LinkPill.svelte'
  import { choosable } from './lib/agents'
  import { narrow, provideApp, type App } from './lib/app.svelte'
  import { refuseStrayFiles } from './lib/files'
  import { arrived, fetchRest, first, later, lazy } from './lib/lazy'
  import { panelPart } from './panels/load'
  import { folded } from './lib/menu.svelte'
  import { conversationHref } from './lib/route'
  import { remembered } from './lib/storage'
  import { actionFor, comboOf } from './lib/way'
  import { t } from './lib/texts'
  import { appOfPage } from './lib/apps'
  import Menu from './shell/Menu.svelte'
  import { backdrop } from './shell/parts'
  import Ongoing from './shell/Ongoing.svelte'
  import Coming from './ui/Coming.svelte'
  import Logo from './ui/Logo.svelte'

  type Props = { app: App }
  let { app }: Props = $props()

  // svelte-ignore state_referenced_locally
  provideApp(app)

  const workspace = $derived(app.workspace)

  const conversation = first(() => import('./conversation/Conversation.svelte'))
  // An address that leads to one does not wait for the server to say so.
  // svelte-ignore state_referenced_locally
  if (app.route.page === 'conversation') void conversation()

  // Only for who is not in yet, so it weighs nothing on who is.
  const entering = lazy(() => import('./entering/Entering.svelte'))
  const accountDoor = lazy(() => import('./entering/AccountDoor.svelte'))
  const join = lazy(() => import('./entering/Join.svelte'))
  const waitingToJoin = later(() => import('./entering/Waiting.svelte'))
  // Only for a new server, and until there is a bot.
  const preparing = lazy(() => import('./preparing/Preparing.svelte'))
  const firstBot = lazy(() => import('./preparing/FirstBot.svelte'))

  // The menu folded, and on a phone the screen of the conversations: each only where it shows.
  const appBar = lazy(() => import('./shell/AppBar.svelte'))
  const conversations = lazy(() => import('./shell/Conversations.svelte'))

  // The extension, in the tab of a page of the program, may ask it for a code.
  $effect(() => {
    if (!app.participates) return
    const listening = import('./lib/extension-home').then((part) => part.answerExtension(app))
    return () => void listening.then((stop) => stop())
  })

  // Not needed to show the first screen.
  const agentsPage = later(() => import('./agents/AgentsPage.svelte'))
  const skillsPage = later(() => import('./skills/SkillsPage.svelte'))
  const routinesPage = later(() => import('./routines/RoutinesPage.svelte'))
  const flowsPage = later(() => import('./flows/FlowsPage.svelte'))
  const boardPage = later(() => import('./board/BoardPage.svelte'))
  const automationsPage = later(() => import('./automations/AutomationsPage.svelte'))
  const agendaPage = later(() => import('./agenda/AgendaPage.svelte'))
  const mailPage = later(() => import('./mail/MailPage.svelte'))
  const memoryPage = later(() => import('./memory/MemoryPage.svelte'))
  const aboutPage = later(() => import('./about/AboutPage.svelte'))
  const settingsPage = later(() => import('./settings/SettingsPage.svelte'))
  const usagePage = later(() => import('./usage/UsagePage.svelte'))
  const limitsView = later(() => import('./limits/LimitsView.svelte'))
  const appsPage = later(() => import('./apps/AppsPage.svelte'))
  const shopPage = lazy(() => import('./shop/open').then((part) => part.openShop()))
  const homePage = later(() => import('./home/HomePage.svelte'))
  const browserPage = later(() => import('./browser/BrowserPage.svelte'))
  // What is inside a conversation and what a bot keeps there.
  const subjectsPage = later(() => import('./inside/SubjectsPage.svelte'))
  const pinsPage = later(() => import('./inside/PinsPage.svelte'))
  const tablesPage = later(() => import('./inside/TablesPage.svelte'))
  const tablePage = later(() => import('./inside/TablePage.svelte'))
  const search = later(() => import('./search/Search.svelte'))
  const emptyProject = lazy(() => import('./EmptyProject.svelte'))
  const openFolder = later(() => import('./folders/FolderPage.svelte'))
  const newConversation = later(() => import('./NewConversation.svelte'))
  const folderDialog = later(() => import('./projects/FolderDialog.svelte'))
  const assembleDialog = later(() => import('./team/AssembleDialog.svelte'))
  const shareSheet = lazy(() => import('./share/ShareSheet.svelte'))
  // Only for who opens them: their apps are off the bar until put there.
  const ofLife = {
    money: lazy(() => import('./things/MoneyPage.svelte')),
    files: lazy(() => import('./files/FilesPage.svelte')),
    lists: lazy(() => import('./things/ListsPage.svelte')),
    health: lazy(() => import('./things/HealthPage.svelte')),
    paginas: lazy(() => import('./live-pages/PagesPage.svelte')),
  }
  const quickNote = lazy(() => import('./things/QuickNote.svelte'))
  const keys = lazy(() => import('./lib/keys'))
  const keysDialog = lazy(() => import('./keys/KeysDialog.svelte'))
  // Only for who turned the short sounds on.
  const sounds = lazy(() => import('./lib/sounds.svelte'))

  const newTeamPage = lazy(() => import('./teams/NewTeamPage.svelte'))
  const teamPanel = lazy(() => import('./teams/TeamPanel.svelte'))
  const teamPerformance = lazy(() => import('./teams/TeamPerformance.svelte'))
  const performancePage = lazy(() => import('./performance/PerformancePage.svelte'))
  const linkDialog = lazy(() => import('./teams/LinkDialog.svelte'))
  const meetingPage = lazy(() => import('./meetings/PlanPage.svelte'))
  // Only while somebody is helping on the server.
  const visitNotice = lazy(() => import('./shell/VisitNotice.svelte'))
  const callScreen = lazy(() => import('./calls/CallScreen.svelte'))
  const ringing = lazy(() => import('./calls/Ringing.svelte'))
  const arrivalDialog = lazy(() => import('./anywhere/ArrivalDialog.svelte'))
  const copyAskDialog = lazy(() => import('./anywhere/CopyAskDialog.svelte'))
  const gotInNotice = lazy(() => import('./anywhere/GotIn.svelte'))
  const returned = lazy(() => import('./anywhere/Returned.svelte'))
  const deskDialog = lazy(() => import('./shell/DeskDialog.svelte'))
  // Only when the server is about to start again, was out, or is being removed.
  const restarts = lazy(() => import('./shell/Restarts.svelte'))
  const removalScreen = lazy(() => import('./care/RemovalScreen.svelte'))
  const notingSession = lazy(() => import('./noting/session.svelte'))
  const outbox = lazy(() => import('./mail/Outbox.svelte'))
  const binNotice = lazy(() => import('./bin/BinNotice.svelte'))

  // Asked for along with the program and not part of it: the first screen does not wait for the way the logo opens it.
  const opening = import('./opening/play')
  /** Takes the logo of the opening away at once. */
  const leave = () => document.getElementById('opening')?.remove()
  /** There is a first screen to draw: the logo of the opening gives way to it once it is there. */
  const ready = $derived(workspace !== undefined || app.link.state === 'signedOut')
  $effect(() => {
    if (ready) void Promise.all([opening, arrived()]).then(([{ openUp }]) => openUp(), leave)
    else if (app.link.state === 'offline') leave()
    else return
    void fetchRest()
  })

  // Notes left when the page was closed, which only who took them sees.
  let restored = false
  $effect(() => {
    if (restored || !workspace || !remembered.read('noting')) return
    restored = true
    void notingSession().then(({ NotingSession }) => NotingSession.restore(app))
  })

  // The call of an address that was kept, or loaded again, is no longer there.
  $effect(() => {
    if (app.route.page === 'call' && !app.call) location.replace(conversationHref(app.route.id))
  })

  /** The step a new server is being prepared at, which only its owner sees. */
  const step = $derived(app.owns ? workspace?.preparing : undefined)
  const botless = $derived(workspace !== undefined && app.participates && choosable(workspace.agents).length === 0 && !app.botLater)
  /** Home and the conversations prepare a new server, or ask for the first bot. The other pages stay reachable. */
  const starting = $derived((app.route.page === 'home' || app.route.page === 'chats') && (step !== undefined || botless))

  $effect(() => {
    const id = app.currentId
    if (id !== undefined) return untrack(() => app.open(id))
  })

  let visible = $state(document.visibilityState === 'visible')
  const shown = $derived(visible ? app.currentId : undefined)
  $effect(() => app.watching(shown, visible ? undefined : false))

  // Said at most this often: the server only needs to know that somebody is at the tab.
  const TOUCH_TOLD_MS = 30_000
  let toldTouch = 0
  function touched() {
    if (!visible || Date.now() - toldTouch < TOUCH_TOLD_MS) return
    toldTouch = Date.now()
    app.touched()
  }

  /** On the tab and, where the browser can, on the icon of the installed app. */
  const waiting = $derived(app.waitingFor(shown))
  $effect(() => {
    if (workspace) void (waiting ? navigator.setAppBadge?.(waiting) : navigator.clearAppBadge?.())?.catch(() => {})
  })

  /** The pages of a conversation, which is what their title names. */
  const talking = $derived(
    ['home', 'share', 'chats', 'conversation', 'browser', 'folder', 'subjects', 'pins', 'tables', 'table'].includes(app.route.page) ||
      (app.route.page === 'agents' && !app.advanced),
  )
  /** On a phone the conversations are a screen of their own. */
  const listing = $derived(narrow.current && app.route.page === 'chats')
  const title = $derived.by(() => {
    if (app.route.page === 'settings') return t.settings
    const named = appOfPage(app.route.page)
    return named && !talking ? t.apps[named.key] : app.current?.title
  })

  /** A field, or anything a dialog holds, keeps its own letters. */
  const typing = (target: EventTarget | null): boolean =>
    target instanceof HTMLElement && (target.isContentEditable || target.closest('input, textarea, select, dialog') !== null)

  function shortcut(event: KeyboardEvent) {
    touched()
    const asks = event.key === '?' && !event.ctrlKey && !event.metaKey && !event.altKey
    const action = asks ? undefined : actionFor(event, app.order.way?.keys)
    // A key with neither Ctrl nor Alt is a letter of whoever is writing.
    if (!(asks || action) || (!/^[CA]-/.test(comboOf(event)) && typing(event.target))) return
    if (action && action !== 'search' && event.repeat) return
    if (action === 'note' && !app.participates) return
    // Where there is nothing to search or keep yet, the browser keeps the keys.
    if (!workspace || starting || app.link.state === 'signedOut') return
    event.preventDefault()
    if (asks) app.keysShown = true
    else if (action === 'search') app.searching = !app.searching
    else if (action === 'note') app.noting = true
    else void keys().then(({ pressed }) => pressed(app, action!))
  }

  // Apart, so that another change of the arrangement does not start the listening anew.
  const soundsOn = $derived(app.order.way?.sounds ?? false)
  $effect(() => {
    if (!soundsOn) return
    let stop: (() => void) | undefined
    let over = false
    void sounds().then(({ listen }) => {
      if (!over) stop = untrack(() => listen(app))
    })
    return () => {
      over = true
      stop?.()
    }
  })
</script>

<svelte:window
  onhashchange={() => app.followRoute()}
  onkeydown={shortcut}
  onpointerdown={touched}
  onpointermove={touched}
  onwheel={touched}
  ondragover={refuseStrayFiles}
  ondrop={refuseStrayFiles}
/>
<svelte:document onvisibilitychange={() => (visible = document.visibilityState === 'visible')} />
<svelte:head><title>{waiting ? `(${waiting}) ` : ''}{title ? `${title} | anarchy` : 'anarchy'}</title></svelte:head>

{#snippet blank()}<main class="flex-1 mid:rounded-[24px] mid:surface"></main>{/snippet}
<!-- While a page is on its way, its shape holds its place. -->
{#snippet coming()}<main class="min-w-0 flex-1 mid:rounded-[24px] mid:surface" aria-busy="true"><Coming /></main>{/snippet}

{#snippet talk(shown: NonNullable<typeof app.current>)}
  <!-- Its place is kept while it comes. -->
  {#await conversation()}{@render coming()}{:then { default: Conversation }}<Conversation conversation={shown} />{/await}
{/snippet}

{#snippet routines(shown: NonNullable<typeof workspace>)}
  {#await routinesPage()}{@render coming()}{:then { default: RoutinesPage }}<RoutinesPage workspace={shown} />{/await}
{/snippet}

{#snippet flows(shown: NonNullable<typeof workspace>)}
  {#await flowsPage()}{@render coming()}{:then { default: FlowsPage }}<FlowsPage workspace={shown} />{/await}
{/snippet}

{#snippet board(shown: NonNullable<typeof workspace>)}
  {#await boardPage()}{@render coming()}{:then { default: BoardPage }}<BoardPage workspace={shown} />{/await}
{/snippet}

{#snippet performance(shown: NonNullable<typeof workspace>)}
  {#await performancePage()}{@render coming()}{:then { default: PerformancePage }}<PerformancePage workspace={shown} />{/await}
{/snippet}

{#snippet automations(shown: NonNullable<typeof workspace>)}
  {#await automationsPage()}{@render coming()}{:then { default: AutomationsPage }}<AutomationsPage workspace={shown} />{/await}
{/snippet}

{#snippet agenda(shown: NonNullable<typeof workspace>)}
  {#await agendaPage()}{@render coming()}{:then { default: AgendaPage }}<AgendaPage workspace={shown} />{/await}
{/snippet}

{#snippet mail(shown: NonNullable<typeof workspace>)}
  {#await mailPage()}{@render coming()}{:then { default: MailPage }}<MailPage workspace={shown} />{/await}
{/snippet}

{#snippet memory(shown: NonNullable<typeof workspace>)}
  {#await memoryPage()}{@render coming()}{:then { default: MemoryPage }}<MemoryPage workspace={shown} />{/await}
{/snippet}

{#snippet settings(shown: NonNullable<typeof workspace>)}
  {#await settingsPage()}{@render coming()}{:then { default: SettingsPage }}<SettingsPage workspace={shown} />{/await}
{/snippet}

{#snippet usage(shown: NonNullable<typeof workspace>)}
  {#await usagePage()}{@render coming()}{:then { default: UsagePage }}<UsagePage workspace={shown} />{/await}
{/snippet}

{#snippet appList(shown: NonNullable<typeof workspace>)}
  {#await appsPage()}{@render coming()}{:then { default: AppsPage }}<AppsPage workspace={shown} />{/await}
{/snippet}

{#snippet skills(shown: NonNullable<typeof workspace>)}
  {#await skillsPage()}{@render coming()}{:then { default: SkillsPage }}<SkillsPage workspace={shown} />{/await}
{/snippet}

{#snippet agents(shown: NonNullable<typeof workspace>)}
  {#await agentsPage()}{@render coming()}{:then { default: AgentsPage }}<AgentsPage workspace={shown} />{/await}
{/snippet}

{#if app.invitation !== undefined && (app.link.state === 'signedOut' || workspace)}
  {const token = $derived(app.invitation)}
  {#await join() then { default: Join }}<Join {token} inside={app.link.state !== 'signedOut'} />{/await}
{/if}

{#if app.link.state === 'signedOut'}
  {#if app.invitation === undefined}
  {const expired = $derived(app.link.expired)}
  {const door = $derived(app.link.door)}
    {#if app.link.waiting}
      {#await waitingToJoin() then { default: Waiting }}<Waiting />{/await}
    {:else if door?.door === 'account'}
      {#await accountDoor() then { default: AccountDoor }}<AccountDoor {door} />{/await}
    {:else}
      {#await entering() then { default: Entering }}<Entering {expired} {door} />{/await}
    {/if}
  {/if}
{:else if workspace}
  <!-- While somebody helps on the server, everybody sees it above all the rest. Without a visit these two are not there. -->
  <div class={workspace.visit ? 'flex h-full flex-col' : 'contents'}>
    {#if workspace.visit}
      {const visit = $derived(workspace.visit!)}
      {#await visitNotice() then { default: VisitNotice }}<VisitNotice until={visit.until} />{/await}
    {/if}
    <div class={workspace.visit ? 'min-h-0 flex-1' : 'contents'}>
      {#if app.guest}
        <!-- The group they were invited to, and nothing else of the program. -->
        <div class="flex h-full gap-3 mid:p-3">
          {#if app.current}{@render talk(app.current)}{:else}{@render blank()}{/if}
        </div>
      {:else if starting && step !== undefined}
        {#await preparing() then { default: Preparing }}<Preparing {workspace} {step} />{/await}
      {:else if starting}
        {#await firstBot() then { default: FirstBot }}<FirstBot {workspace} />{/await}
      {:else if listing}
        {#await conversations() then { default: Conversations }}<Conversations {workspace} />{/await}
      {:else}
        <div class="relative isolate flex h-full gap-3 mid:p-3">
          {#if app.route.page === 'home' || app.route.page === 'share'}
            {#await backdrop() then { default: Backdrop }}<Backdrop place="behind" />{/await}
          {/if}
          {#if !narrow.current}
            {#if folded(talking)}
              <!-- The room of the bar is kept while it comes. -->
              {#await appBar()}
                <div class="w-21 flex-none"></div>
              {:then { default: AppBar }}
                <AppBar />
              {/await}
            {:else}
              <Menu {workspace} />
            {/if}
          {/if}
          {#if app.route.page === 'home' || app.route.page === 'share'}
            {#await homePage()}{@render coming()}{:then { default: HomePage }}<HomePage {workspace} />{/await}
          {:else if app.route.page === 'apps'}
            {@render appList(workspace)}
          {:else if app.route.page === 'agents'}
            {@render agents(workspace)}
          {:else if app.route.page === 'skills'}
            {@render skills(workspace)}
          {:else if app.route.page === 'routines'}
            {@render routines(workspace)}
          {:else if app.route.page === 'board'}
            {@render board(workspace)}
          {:else if app.route.page === 'performance'}
            {@render performance(workspace)}
          {:else if app.route.page === 'automations'}
            {@render automations(workspace)}
          {:else if app.route.page === 'flows'}
            {@render flows(workspace)}
          {:else if app.route.page === 'agenda'}
            {@render agenda(workspace)}
          {:else if app.route.page === 'email'}
            {@render mail(workspace)}
          {:else if app.route.page === 'about' && app.participates}
            {#await aboutPage()}{@render coming()}{:then { default: AboutPage }}<AboutPage {workspace} part={app.route.part} />{/await}
          {:else if app.route.page === 'memory' || app.route.page === 'about'}
            <!-- Who only reads is not told what is known of anybody, and reads the pages. -->
            {@render memory(workspace)}
          {:else if app.route.page === 'money' || app.route.page === 'lists' || app.route.page === 'health' || app.route.page === 'paginas' || app.route.page === 'files'}
            {#await ofLife[app.route.page]()}{@render coming()}{:then { default: Page }}<Page {workspace} />{/await}
          {:else if app.route.page === 'prontos'}
            {#await shopPage()}{@render coming()}{:then { default: ShopPage }}<ShopPage {workspace} />{/await}
          {:else if app.route.page === 'team'}
            {const team = $derived(workspace.teams?.find((one) => one.conversationId === (app.route.page === 'team' ? app.route.id : undefined)))}
            {#if team}
              {#if app.route.performance && app.participates}
                {#await teamPerformance()}{@render coming()}{:then { default: TeamPerformance }}
                  {#key team.conversationId}<TeamPerformance {workspace} {team} />{/key}
                {/await}
              {:else}
                {#await teamPanel()}{@render coming()}{:then { default: TeamPanel }}
                  {#key team.conversationId}<TeamPanel {workspace} {team} />{/key}
                {/await}
              {/if}
            {:else if app.route.id === undefined && app.manages}
              {#await newTeamPage()}{@render coming()}{:then { default: NewTeamPage }}<NewTeamPage {workspace} />{/await}
            {:else}
              {@render blank()}
            {/if}
          {:else if app.route.page === 'folder' && narrow.current}
            {#await openFolder()}{@render coming()}{:then { default: FolderPage }}<FolderPage {workspace} id={app.route.id} />{/await}
          {:else if app.route.page === 'settings'}
            {@render settings(workspace)}
          {:else if app.route.page === 'usage'}
            {@render usage(workspace)}
          {:else if app.route.page === 'limits'}
            {#await limitsView() then { default: LimitsView }}<LimitsView />{/await}
          {:else if app.route.page === 'panel'}
            <main class="flex min-h-0 min-w-0 flex-1 flex-col">
              {#await panelPart() then { default: Panel }}<Panel name={app.route.name} />{/await}
            </main>
          {:else if app.route.page === 'browser' && app.participates}
            {#if app.current}
              {#await browserPage()}{@render coming()}{:then { default: BrowserPage }}
                {#key app.current}<BrowserPage conversation={app.current} />{/key}
              {/await}
            {/if}
          {:else if app.route.page === 'subjects'}
            {const id = $derived(app.route.id)}
            {#await subjectsPage()}{@render coming()}{:then { default: SubjectsPage }}<SubjectsPage agentId={id} />{/await}
          {:else if app.route.page === 'tables'}
            {const id = $derived(app.route.id)}
            {#await tablesPage()}{@render coming()}{:then { default: TablesPage }}<TablesPage agentId={id} />{/await}
          {:else if app.route.page === 'table'}
            {const id = $derived(app.route.id)}
            {#await tablePage()}{@render coming()}{:then { default: TablePage }}<TablePage {id} />{/await}
          {:else if app.route.page === 'pins' && app.current}
            {#await pinsPage()}{@render coming()}{:then { default: PinsPage }}<PinsPage conversation={app.current} />{/await}
          {:else if app.route.page === 'meeting' && app.current}
            {#await meetingPage()}{@render coming()}{:then { default: PlanPage }}
              {#key app.current}<PlanPage conversation={app.current} />{/key}
            {/await}
          {:else if app.route.page === 'call' && app.call && app.current}
            {const call = $derived(app.call!)}
            {#await callScreen() then { default: CallScreen }}<CallScreen conversation={app.current} {call} />{/await}
          {:else if app.current}
            {@render talk(app.current)}
          {:else if workspace.project && workspace.conversations.length === 0 && app.participates}
            {const shown = $derived({ ...workspace, project: workspace.project })}
            {#await emptyProject()}
              {@render blank()}
            {:then { default: EmptyProject }}
              <EmptyProject workspace={shown} />
            {/await}
          {:else}
            {@render blank()}
          {/if}
        </div>
      {/if}
    </div>
  </div>

  <!-- Pages with no field of their own still say a call is on, or that a meeting is noted. What
       was just sent may be stopped from any page. -->
  {const ongoing = $derived((app.call || app.phone.ongoing || app.notetaking) && !['call', 'conversation'].includes(app.route.page))}
  {const gotIn = $derived(app.owns ? workspace.anywhere?.gotIn : undefined)}
  {const restarting = $derived(workspace.restarting || workspace.wasOut)}
  {#if ongoing || workspace.mailLeaving || app.binned || gotIn || restarting}
    <div class="fixed inset-x-3 bottom-3 z-10 mx-auto flex max-w-105 flex-col gap-2">
      {#if workspace.mailLeaving}
        {const leaving = $derived(workspace.mailLeaving)}
        {#await outbox() then { default: Outbox }}<Outbox {leaving} />{/await}
      {/if}
      {#if app.binned}
        {#await binNotice() then { default: BinNotice }}<BinNotice id={app.binned} />{/await}
      {/if}
      {#if ongoing}<Ongoing />{/if}
      {#if restarting}
        {#await restarts() then { default: Restarts }}<Restarts />{/await}
      {/if}
      {#if gotIn}
        {#await gotInNotice() then { default: GotIn }}<GotIn {gotIn} />{/await}
      {/if}
    </div>
  {/if}
  {#if app.phone.ringing && !app.call}
    {const ring = $derived(app.phone.ringing!)}
    {#await ringing() then { default: Ringing }}<Ringing ringing={ring} />{/await}
  {/if}
  {#if app.owns && workspace.anywhere?.arrivals.length}
    {const arrivals = $derived(workspace.anywhere!.arrivals)}
    {#await arrivalDialog() then { default: ArrivalDialog }}<ArrivalDialog {arrivals} />{/await}
  {/if}
  {#if app.owns && workspace.anywhere?.copyAsked}
    {const asked = $derived(workspace.anywhere!.copyAsked!)}
    {#await copyAskDialog() then { default: CopyAskDialog }}<CopyAskDialog {asked} />{/await}
  {/if}
  {#if workspace.removal}
    {const removal = $derived(workspace.removal!)}
    {#await removalScreen() then { default: RemovalScreen }}<RemovalScreen {removal} />{/await}
  {/if}
  {#if app.route.page === 'returned'}
    {const back = $derived(app.route)}
    {#await returned() then { default: Returned }}<Returned kind={back.kind} value={back.value} />{/await}
  {/if}
  {#if app.route.page === 'home' && app.route.desk}
    {const of = $derived(app.route.desk!)}
    {#await deskDialog() then { default: DeskDialog }}<DeskDialog {of} />{/await}
  {/if}
  {#if app.route.page === 'share' && app.participates}
    {#await shareSheet() then { default: ShareSheet }}<ShareSheet {workspace} />{/await}
  {/if}
  {#if app.composing && app.participates}
    {#await newConversation() then { default: NewConversation }}<NewConversation {workspace} />{/await}
  {/if}
  {#if app.limitsShown}
    {#await limitsView() then { default: LimitsView }}<LimitsView dialog />{/await}
  {/if}
  {#if app.noting && app.participates}
    {#await quickNote() then { default: QuickNote }}<QuickNote />{/await}
  {/if}
  {#if app.searching}
    {#await search() then { default: Search }}<Search />{/await}
  {/if}
  {#if app.keysShown}
    {#await keysDialog() then { default: KeysDialog }}<KeysDialog />{/await}
  {/if}
  {#if app.linking}
    {const team = $derived(workspace.teams?.find((one) => one.conversationId === app.linking))}
    {#if team && app.owns}
      {#await linkDialog() then { default: LinkDialog }}<LinkDialog {workspace} {team} />{/await}
    {/if}
  {/if}
  {#if app.assembling}
    {#await assembleDialog() then { default: AssembleDialog }}<AssembleDialog {workspace} />{/await}
  {/if}
  {#if app.openingFolder}
    {#await folderDialog() then { default: FolderDialog }}<FolderDialog {workspace} />{/await}
  {/if}
{:else if app.link.state === 'offline'}
  <!-- Nothing to show yet, and the connection keeps being tried. The logo stays where the opening had it. -->
  <main class="grid h-full grid-rows-[1fr_auto_1fr] justify-items-center p-4 text-center">
    <div class="opening-logo row-start-2 flex"><Logo /></div>
    <div class="flex w-full max-w-80 flex-col items-center gap-4 self-start pt-6">
      <h1 class="text-18 font-semibold">{t.unreachable}</h1>
      <p class="text-muted">{t.checkProgram}</p>
      <div class="w-full text-left"><LinkPill /></div>
    </div>
  </main>
{/if}
