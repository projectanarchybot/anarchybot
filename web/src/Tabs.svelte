<script lang="ts">
  import { useApp } from './lib/app.svelte'
  import { AGENTS, CONVERSATIONS, MORE, REQUESTS, sectionOf, type Route } from './lib/route'
  import { underMore } from './lib/sections'
  import { t } from './lib/texts'
  import Count from './ui/Count.svelte'
  import Icon from './ui/Icon.svelte'
  import type { IconName } from './ui/icons'

  const app = useApp()

  type Tab = { page: Route['page']; href: string; icon: IconName; label: string }

  const more: Tab = { page: 'more', href: MORE, icon: 'menu', label: t.more }
  const everything: Tab[] = [
    { page: 'home', href: '#/', icon: 'messages', label: t.conversations },
    { page: 'requests', href: REQUESTS, icon: 'inbox', label: t.requests },
    { page: 'agents', href: AGENTS, icon: 'users', label: t.agents },
    more,
  ]
  const simple: Tab[] = [
    { page: 'home', href: '#/', icon: 'sun', label: t.homeName },
    { page: 'conversations', href: CONVERSATIONS, icon: 'messageCircle', label: t.conversations },
    more,
  ]
  const tabs = $derived(app.simple ? simple : everything)
</script>

<!-- The sections of the app on a phone, where the column beside does not fit. -->
<nav class="flex-none px-4 pt-2 pb-[max(12px,env(safe-area-inset-bottom))]" aria-label={t.sections}>
  <ul class="flex h-16 items-center rounded-full surface px-1.5">
    {#each tabs as tab (tab.page)}
      {const current = $derived(tab.page === 'more' ? underMore(app.route.page) : tab.page === sectionOf(app.route.page))}
      <li class="flex-1">
        <a
          href={tab.href}
          class={[
            'relative flex h-12.5 flex-col items-center justify-center gap-px rounded-full text-12 leading-4 font-medium',
            current ? 'bg-field' : 'text-muted',
          ]}
          aria-current={current ? 'page' : undefined}
        >
          <Icon name={tab.icon} size={20} />{tab.label}
          {#if tab.page === 'requests' && app.requestsWaiting > 0}
            <Count value={app.requestsWaiting} class="absolute top-0 left-1/2 ml-1" />
          {/if}
        </a>
      </li>
    {/each}
  </ul>
</nav>
