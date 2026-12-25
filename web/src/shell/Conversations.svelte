<script lang="ts">
  import LinkPill from '../conversation/LinkPill.svelte'
  import { useApp } from '../lib/app.svelte'
  import type { Workspace } from '../lib/protocol'
  import { t } from '../lib/texts'
  import IconButton from '../ui/IconButton.svelte'
  import Logo from '../ui/Logo.svelte'
  import Contacts from './Contacts.svelte'
  import { backdrop } from './parts'
  import Project from './Project.svelte'
  import Spending from './Spending.svelte'
  import Tabs from './Tabs.svelte'

  type Props = { workspace: Workspace }
  let { workspace }: Props = $props()

  const app = useApp()
</script>

<!-- The screen of the conversations of a phone, where there is no room for the menu beside. -->
<div class="menu-tone relative isolate flex h-full w-full flex-col">
  <main class="flex min-h-0 flex-1 flex-col gap-2 overflow-y-auto px-3.5 pt-2">
    <h1 class="sr-only">{t.conversations}</h1>
    <!-- The scene at the top goes with the list as it scrolls, so that nothing is read over it. -->
    <div class="relative flex-none">
      {#await backdrop() then { default: Backdrop }}<Backdrop place="phone" />{/await}
      <header class="menu-top flex h-14 items-center gap-2.5 pl-1">
        <Logo size={30} />
        <span class="min-w-0 flex-1 truncate text-22 font-bold">anarchy</span>
        <IconButton icon="search" label={t.openSearch} size={44} iconSize={20} onclick={() => (app.searching = true)} />
      </header>
      <div class="menu-vista"></div>
    </div>
    <LinkPill />
    <Project {workspace} />
    <Contacts {workspace} />
    <Spending {workspace} brief />
    <div class="relative -mx-3.5 min-h-0 flex-1">
      {#await backdrop() then { default: Backdrop }}<Backdrop place="band" />{/await}
    </div>
  </main>
  <Tabs />
</div>
