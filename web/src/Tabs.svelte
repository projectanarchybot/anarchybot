<script lang="ts">
  import { AGENTS } from './lib/route'
  import { t } from './lib/texts'
  import Icon from './ui/Icon.svelte'
  import type { IconName } from './ui/icons'

  type Props = { current: 'home' | 'agents' }
  let { current }: Props = $props()

  /** A screen that does not exist yet has no address, and its tab stays closed. */
  const tabs: { page?: Props['current']; href?: string; icon: IconName; label: string }[] = [
    { page: 'home', href: '#/', icon: 'messages', label: t.conversations },
    { icon: 'inbox', label: t.requests },
    { page: 'agents', href: AGENTS, icon: 'users', label: t.agents },
    { icon: 'settings', label: t.settings },
  ]
</script>

<!-- The sections of the app on a phone, where the column beside does not fit. -->
<nav class="flex-none px-4 pt-2 pb-[max(12px,env(safe-area-inset-bottom))]" aria-label={t.sections}>
  <ul class="flex h-16 items-center rounded-full surface px-1.5">
    {#each tabs as tab (tab.icon)}
      <li class="flex-1">
        {#if tab.href}
          <a href={tab.href} class={['tab', tab.page === current ? 'bg-field' : 'text-muted']} aria-current={tab.page === current ? 'page' : undefined}>
            <Icon name={tab.icon} size={20} />{tab.label}
          </a>
        {:else}
          <button type="button" class="tab w-full text-muted" disabled><Icon name={tab.icon} size={20} />{tab.label}</button>
        {/if}
      </li>
    {/each}
  </ul>
</nav>

<style>
  .tab {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 1px;
    height: 50px;
    border-radius: 25px;
    font-size: 12px;
    font-weight: 500;
    line-height: 16px;
  }
</style>
