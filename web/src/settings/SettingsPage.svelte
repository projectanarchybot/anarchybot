<script lang="ts">
  import { narrow, useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import type { Workspace } from '../lib/protocol'
  import { MORE, SETTINGS, type SettingsGroup } from '../lib/route'
  import { t } from '../lib/texts'
  import Tabs from '../Tabs.svelte'
  import Alert from '../ui/Alert.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import Spinner from '../ui/Spinner.svelte'
  import AccessCard from './AccessCard.svelte'
  import BackupCard from './BackupCard.svelte'
  import ConnectorsCard from './ConnectorsCard.svelte'
  import GroupList from './GroupList.svelte'
  import LanguageCard from './LanguageCard.svelte'
  import ModelsCard from './ModelsCard.svelte'
  import SpendLimitCard from './SpendLimitCard.svelte'
  import ThemeCard from './ThemeCard.svelte'
  import VaultCard from './VaultCard.svelte'

  type Props = { workspace: Workspace }
  let { workspace }: Props = $props()

  const app = useApp()
  const loading = new Asking()
  // What changed in another tab since the last visit is seen too.
  void loading.run(() => app.change({ type: 'settings' }))

  const settings = $derived(app.settings)
  const group = $derived(app.route.page === 'settings' ? app.route.group : undefined)
  const used = $derived(workspace.spend?.usedUsd ?? 0)
  const estimated = $derived(workspace.spend?.estimated)
  const alone = $derived(narrow.current ? group : undefined)
</script>

{#snippet card(name: SettingsGroup)}
  {#if settings}
    {#if name === 'modelos'}
      <ModelsCard engines={settings.engines} wanted={group === name} />
    {:else if name === 'limite'}
      <SpendLimitCard limit={settings.limitUsd} {used} {estimated} wanted={group === name} />
    {:else if name === 'conectores'}
      <ConnectorsCard connectors={settings.connectors} wanted={group === name} />
    {:else if name === 'cofre'}
      <VaultCard secrets={settings.secrets} agents={workspace.agents} wanted={group === name} />
    {:else if name === 'backup'}
      <BackupCard backup={settings.backup} wanted={group === name} />
    {:else}
      <AccessCard sessions={settings.sessions} wanted={group === name} />
    {/if}
  {/if}
{/snippet}

<div class="flex min-h-0 min-w-0 flex-1 flex-col max-mid:h-full">
  <main class="flex min-h-0 flex-1 flex-col mid:overflow-hidden mid:rounded-[24px] mid:surface">
    <header class="flex flex-none items-center gap-2 px-7 py-6 max-mid:px-4 max-mid:py-3">
      {#if narrow.current}<IconButton icon="chevronLeft" label={t.back} size={44} iconSize={22} href={alone ? SETTINGS : MORE} />{/if}
      <h1 class="min-w-0 flex-1 text-28 font-semibold max-mid:text-22">{alone ? t.settingsPage.groups[alone] : t.settings}</h1>
      {#if !narrow.current}<p class="text-13 text-muted">{t.settingsPage.keptHere}</p>{/if}
    </header>

    <div class="min-h-0 flex-1 overflow-y-auto px-7 pb-7 max-mid:px-4 max-mid:pb-2">
      {#if loading.failure}<Alert>{loading.failure}</Alert>{/if}
      {#if !settings}
        {#if loading.busy}<Spinner label={t.settingsPage.loading} />{/if}
      {:else if alone}
        {@render card(alone)}
      {:else if narrow.current}
        <div class="flex flex-col gap-3"><GroupList {settings} {used} {estimated} /></div>
      {:else}
        <div class="grid grid-cols-[repeat(auto-fill,minmax(280px,1fr))] items-start gap-3.5">
          <div class="flex flex-col gap-3.5">
            {@render card('modelos')}
            {@render card('conectores')}
            <LanguageCard />
          </div>
          <div class="flex flex-col gap-3.5">
            {@render card('limite')}
            {@render card('cofre')}
          </div>
          <div class="flex flex-col gap-3.5">
            <ThemeCard />
            {@render card('backup')}
            {@render card('acesso')}
          </div>
        </div>
      {/if}
    </div>
  </main>
  {#if narrow.current}<Tabs />{/if}
</div>
