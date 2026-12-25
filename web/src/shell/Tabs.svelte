<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { appOf, marked, type AppKey } from '../lib/apps'
  import { t } from '../lib/texts'
  import Count from '../ui/Count.svelte'
  import Icon from '../ui/Icon.svelte'
  import NewDot from '../ui/NewDot.svelte'

  const app = useApp()
  const tabs: AppKey[] = ['inicio', 'conversas', 'quadro', 'apps']
  const current = $derived(marked(app.route.page, tabs))
</script>

<!-- The apps of a phone, where the bar beside does not fit. -->
<nav class="flex-none px-4 pt-2 pb-[max(12px,env(safe-area-inset-bottom))]" aria-label={t.sections}>
  <ul class="flex h-16 items-center rounded-full surface px-1.5">
    {#each tabs as key (key)}
      {const one = appOf(key)}
      <li class="flex-1">
        <a
          href={one.href}
          class={[
            'relative flex h-12.5 flex-col items-center justify-center gap-px rounded-full text-12 leading-4 font-medium',
            current === key ? 'bg-field' : 'text-muted',
          ]}
          aria-current={current === key ? 'page' : undefined}
        >
          <Icon name={one.icon} size={20} color={current === key ? one.color : undefined} />{t.apps[key]}
          {#if key === 'inicio' && app.requestsWaiting > 0}
            <Count value={app.requestsWaiting} class="absolute top-0 left-1/2 ml-1" />
          {/if}
          <!-- The e-mail is inside Apps on a phone. -->
          {#if key === 'apps' && app.newMail}<NewDot />{/if}
        </a>
      </li>
    {/each}
  </ul>
</nav>
