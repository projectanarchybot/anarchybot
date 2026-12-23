<script lang="ts">
  import type { BrowserCommand, BrowserTab } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import Icon from '../ui/Icon.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import { bare } from './address'

  type Props = { tabs: BrowserTab[]; send: (command: BrowserCommand) => void }
  let { tabs, send }: Props = $props()
</script>

<h2 class="px-2 text-13 text-muted">{t.browser.tabs(tabs.length)}</h2>
<ul class="flex flex-col gap-2">
  {#each tabs as tab (tab.id)}
    {const name = $derived(tab.title || bare(tab.url))}
    <li class={['flex items-center gap-1 rounded-[20px] bg-field pr-2', tab.shown && 'ring-2 ring-blue ring-inset']}>
      <button type="button" class="flex min-h-16 min-w-0 flex-1 items-center gap-3 pl-3.5 text-left" aria-current={tab.shown ? 'page' : undefined} onclick={() => send({ type: 'switchTab', id: tab.id })}>
        <Icon name="globe" size={28} color={tab.shown ? 'blue' : undefined} class={tab.shown ? undefined : 'text-muted'} />
        <span class="flex min-w-0 flex-col">
          <span class="truncate text-15 leading-5 font-semibold">{name}</span>
          <span class="truncate text-13 leading-[18px] text-muted">{bare(tab.url)}</span>
        </span>
      </button>
      <IconButton icon="x" label={t.browser.closeTab(name)} size={44} look="muted" disabled={tabs.length === 1} onclick={() => send({ type: 'closeTab', id: tab.id })} />
    </li>
  {/each}
</ul>
