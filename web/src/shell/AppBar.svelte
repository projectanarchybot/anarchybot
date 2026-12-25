<script module lang="ts">
  import { lazy } from '../lib/lazy'

  // Only for the owner, and never on a phone.
  const rings = lazy(() => import('../limits/Rings.svelte'))
</script>

<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { marked, shownApps } from '../lib/apps'
  import { fold, takesFocus, toggle } from '../lib/menu.svelte'
  import { SETTINGS } from '../lib/route'
  import { t } from '../lib/texts'
  import Icon from '../ui/Icon.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import Logo from '../ui/Logo.svelte'
  import { arrange } from './arrange'

  const app = useApp()
  const shown = $derived(shownApps(app.advanced, app.bar, app.linked))
  const current = $derived(marked(app.route.page, shown.map((one) => one.key)))
  const me = $derived(app.myName || t.owner)
  /** More apps than a common screen has room for at the full size. */
  const tight = $derived(shown.length > 8)
</script>

<!-- The bar is as wide as its longest name at the common letter size: with larger letters the names
     would be cut, so its own stay as they are. -->
<!-- The menu folded. The conversations have no line here to go to, so theirs opens it. -->
<nav class="flex w-21 flex-none flex-col items-center gap-1 py-1 [--text-12--line-height:17px] [--text-12:12px]" aria-label={t.sections}>
  <Logo size={40} />
  <span class="contents" {@attach takesFocus}><IconButton icon="menu" label={t.unfoldMenu} size={44} iconSize={20} onclick={() => toggle(false)} /></span>
  <ul class="mt-1 flex w-full min-h-0 flex-col gap-1 overflow-y-auto">
    {#each shown as one (one.key)}
      <!-- The way to every other app stays in view when the rest scrolls. -->
      {const moves = $derived(one.key !== 'inicio' && one.key !== 'apps')}
      <li class={['relative flex-none', one.key === 'apps' && 'sticky bottom-0 bg-window']} data-arrange={moves ? one.key : undefined}>
        <a
          href={one.href}
          class={[
            'relative flex w-full flex-col items-center justify-center gap-[3px] rounded-[18px] text-12',
            tight ? 'h-13' : 'h-16',
            one.key === current ? 'bg-card font-semibold shadow-[0_1px_3px_#0000001a]' : 'font-medium text-muted hover:text-ink',
          ]}
          aria-current={one.key === current ? 'page' : undefined}
          onclick={one.key === 'conversas' ? () => fold(false) : undefined}
        >
          <Icon name={one.icon} size={22} color={one.key === current ? one.color : undefined} />{t.apps[one.key]}
          {#if one.key === 'inicio' && app.requestsWaiting > 0}
            <span class="absolute top-1 right-2 flex h-5 min-w-5 items-center justify-center rounded-full bg-orange-soft px-1 text-12 font-semibold text-orange-ink">{app.requestsWaiting}</span>
          {/if}
        </a>
        {#if moves}
          {#await arrange() then { default: Arrange }}<Arrange kind="app" id={one.key} name={t.apps[one.key]} />{/await}
        {/if}
      </li>
    {/each}
  </ul>
  <span class="flex-1"></span>
  {#if app.owns}
    {#await rings() then { default: Rings }}<Rings beside={tight} />{/await}
  {/if}
  <span class="text-muted"><IconButton icon="settings" label={t.settings} size={44} iconSize={20} href={SETTINGS} /></span>
  <a class="flex size-10 flex-none items-center justify-center rounded-full bg-strong font-semibold text-on-strong" href={SETTINGS} aria-label={me} title={me}>
    {me.slice(0, 1).toUpperCase()}
  </a>
</nav>
