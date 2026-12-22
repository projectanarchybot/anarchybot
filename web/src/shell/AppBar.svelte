<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { appOfPage, inBar } from '../lib/apps'
  import { SETTINGS } from '../lib/route'
  import { t } from '../lib/texts'
  import Icon from '../ui/Icon.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import Logo from '../ui/Logo.svelte'

  const app = useApp()
  const shown = $derived(inBar(app.advanced, app.bar))
  const current = $derived(appOfPage(app.route.page)?.key)
  const me = $derived(app.workspace?.people?.find((one) => one.id === (app.workspace?.me?.id ?? 'owner'))?.name || t.owner)
</script>

<nav class="flex w-21 flex-none flex-col items-center gap-1 py-1" aria-label={t.sections}>
  <Logo />
  <ul class="mt-2 flex w-full min-h-0 flex-col gap-1 overflow-y-auto">
    {#each shown as one (one.key)}
      <li>
        <a
          href={one.href}
          class={[
            'relative flex h-16 w-full flex-col items-center justify-center gap-[3px] rounded-[18px] text-12',
            one.key === current ? 'bg-card font-semibold shadow-[0_1px_3px_#0000001a]' : 'font-medium text-muted hover:text-ink',
          ]}
          aria-current={one.key === current ? 'page' : undefined}
        >
          <Icon name={one.icon} size={22} />{t.apps[one.key]}
          {#if one.key === 'pedidos' && app.requestsWaiting > 0}
            <span class="absolute top-1 right-2 flex h-5 min-w-5 items-center justify-center rounded-full bg-orange-soft px-1 text-12 font-semibold text-orange-ink">{app.requestsWaiting}</span>
          {/if}
        </a>
      </li>
    {/each}
  </ul>
  <span class="flex-1"></span>
  <span class="text-muted"><IconButton icon="settings" label={t.settings} size={44} iconSize={20} href={SETTINGS} /></span>
  <a class="flex size-10 flex-none items-center justify-center rounded-full bg-strong font-semibold text-on-strong" href={SETTINGS} aria-label={me} title={me}>
    {me.slice(0, 1).toUpperCase()}
  </a>
</nav>
