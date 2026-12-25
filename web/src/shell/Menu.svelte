<script module lang="ts">
  import { lazy } from '../lib/lazy'

  // Only for the owner.
  const rings = lazy(() => import('../limits/Rings.svelte'))
</script>

<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { marked, shownApps } from '../lib/apps'
  import { takesFocus, toggle } from '../lib/menu.svelte'
  import type { Workspace } from '../lib/protocol'
  import { SETTINGS, settingsHref } from '../lib/route'
  import { t } from '../lib/texts'
  import Count from '../ui/Count.svelte'
  import NewDot from '../ui/NewDot.svelte'
  import Icon from '../ui/Icon.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import Logo from '../ui/Logo.svelte'
  import AppItem from './AppItem.svelte'
  import Contacts from './Contacts.svelte'
  import { backdrop, myFace } from './parts'
  import Project from './Project.svelte'
  import Spending from './Spending.svelte'

  type Props = { workspace: Workspace }
  let { workspace }: Props = $props()

  const app = useApp()
  const inView = $derived(shownApps(app.advanced, app.bar, app.linked))
  const current = $derived(marked(app.route.page, inView.map((one) => one.key)))
  /** The conversations have their lists right below, and no line of their own. */
  const rows = $derived(inView.filter((one) => one.key !== 'conversas'))
  const me = $derived(app.myName || t.owner)
  /** E-mail, or the way to it when it is not in view. */
  const mailEntry = $derived(marked('email', inView.map((one) => one.key)))
</script>

{#snippet letter()}
  <span class="flex size-8.5 flex-none items-center justify-center rounded-full bg-avatar font-bold text-white" aria-hidden="true">{me.slice(0, 1).toUpperCase()}</span>
{/snippet}

<!-- One panel, whose top and foot stay still while what is between them scrolls as one. -->
<div class="menu-tone relative isolate flex w-74 flex-none flex-col overflow-hidden rounded-[24px] px-2.5">
  {#await backdrop() then { default: Backdrop }}<Backdrop place="top" />{/await}
  <header class="menu-top flex h-16 flex-none items-center gap-[9px] pl-2">
    <Logo size={30} />
    <span class="min-w-0 flex-1 truncate text-22 font-bold">anarchy</span>
    <IconButton icon="search" label={t.openSearch} keys="Control+K" size={36} onclick={() => (app.searching = true)} />
    <span class="contents" {@attach takesFocus}><IconButton icon="menu" label={t.foldMenu} size={36} onclick={() => toggle(true)} /></span>
  </header>
  <div class="menu-vista flex-none"></div>

  <div class="-mx-1 flex min-h-0 flex-[0_1_auto] flex-col gap-2 overflow-y-auto px-1 pb-1 [scrollbar-width:thin]">
    <Project {workspace} />
    <nav class="flex-none" aria-label={t.sections}>
      <ul class="flex flex-col">
        {#each rows as one (one.key)}
          <AppItem
            {one}
            current={one.key === current}
            link={[
              'flex min-h-9.5 items-center gap-3 rounded-[13px] px-3 text-15 leading-5',
              one.key === current ? 'bg-card font-semibold shadow-[0_1px_3px_#0000001a]' : 'font-medium',
            ]}
          >
            <Icon name={one.icon} size={19} color={one.key === current ? one.color : undefined} class={one.key === current ? '' : 'text-muted'} />
            <span class="min-w-0 flex-1 truncate">{t.apps[one.key]}</span>
            {#if one.key === 'inicio' && app.requestsWaiting > 0}<Count value={app.requestsWaiting} solid />{/if}
            {#if one.key === mailEntry && app.newMail}<span class="relative size-5.5 flex-none"><NewDot /></span>{/if}
          </AppItem>
        {/each}
      </ul>
    </nav>
    <Contacts {workspace} />
  </div>

  <!-- What is left of the height, where the scene shows with nothing written on it. -->
  <div class="relative -mx-2.5 min-h-0 flex-1">
    {#await backdrop() then { default: Backdrop }}<Backdrop place="band" />{/await}
  </div>

  <Spending {workspace} />
  {#if app.owns}
    {#await rings() then { default: Rings }}<Rings low />{/await}
  {/if}
  <footer class="flex min-h-15.5 flex-none items-center gap-1.5 border-t border-line px-1.5">
    <a class="flex min-w-0 flex-1 items-center gap-2.5 rounded-full" href={SETTINGS} title={me}>
      {#await myFace()}{@render letter()}{:then { default: MyFace }}<MyFace name={me} size={34} {letter} wave />{/await}
      <span class="truncate text-15 font-semibold">{me}</span>
    </a>
    <span class="flex text-muted">
      {#if app.manages}<IconButton icon="userPlus" label={t.invitePeople} size={36} href={settingsHref('pessoas')} />{/if}
      <IconButton icon="bell" label={t.noticesLink} size={36} href={settingsHref('avisos')} />
      <IconButton icon="settings" label={t.settings} size={36} href={SETTINGS} />
    </span>
  </footer>
</div>
