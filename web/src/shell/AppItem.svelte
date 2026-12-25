<script lang="ts">
  import type { Snippet } from 'svelte'
  import type { ClassValue } from 'svelte/elements'
  import type { AppEntry } from '../lib/apps'
  import { t } from '../lib/texts'
  import { arrange } from './arrange'

  type Props = {
    one: AppEntry
    current: boolean
    /** Classes of the line and of its link, by the menu it is in. */
    line?: ClassValue
    link: ClassValue
    onclick?: () => void
    children: Snippet
  }
  let { one, current, line, link, onclick, children }: Props = $props()

  /** Home stays on top and the way to every other app at the end. */
  const moves = $derived(one.key !== 'inicio' && one.key !== 'apps')
</script>

<!-- One app of the menu, folded or open: the way to it, and what moves it. -->
<li class={['relative flex-none', line]} data-arrange={moves ? one.key : undefined}>
  <a href={one.href} class={link} aria-current={current ? 'page' : undefined} {onclick}>{@render children()}</a>
  {#if moves}
    {#await arrange() then { default: Arrange }}<Arrange kind="app" id={one.key} name={t.apps[one.key]} />{/await}
  {/if}
</li>
