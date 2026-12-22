<script module lang="ts">
  import { later } from '../../lib/lazy'

  // Only for the owner, who may never open it.
  const peoplePage = later(() => import('../../people/PeoplePage.svelte'))
</script>

<script lang="ts">
  import { untrack } from 'svelte'
  import EngineList from '../../engines/EngineList.svelte'
  import { narrow, useApp } from '../../lib/app.svelte'
  import { Asking } from '../../lib/asking.svelte'
  import type { Workspace } from '../../lib/protocol'
  import { MORE, SETTINGS, settingsHref, type SettingsGroup } from '../../lib/route'
  import { t } from '../../lib/page-texts'
  import SectionPage from '../../SectionPage.svelte'
  import AccessCard from '../../settings/AccessCard.svelte'
  import BackupCard from '../../settings/BackupCard.svelte'
  import { groupLooks, SHARED_GROUPS } from '../../settings/groups'
  import InstallCard from '../../settings/InstallCard.svelte'
  import LanguageCard from '../../settings/LanguageCard.svelte'
  import ModeSwitch from '../../settings/ModeSwitch.svelte'
  import NoticesCard from '../../settings/NoticesCard.svelte'
  import PlacesCard from '../../settings/PlacesCard.svelte'
  import SpendLimitCard from '../../settings/SpendLimitCard.svelte'
  import ThemeCard from '../../settings/ThemeCard.svelte'
  import Alert from '../../ui/Alert.svelte'
  import Icon from '../../ui/Icon.svelte'
  import LinkRow from '../../ui/LinkRow.svelte'
  import Spinner from '../../ui/Spinner.svelte'
  import AssistantForm from './AssistantForm.svelte'

  type Props = { workspace: Workspace }
  let { workspace }: Props = $props()

  const app = useApp()
  const loading = new Asking()
  void loading.run(() => app.change({ type: 'settings' }))

  type Group = keyof typeof t.plain.groups & SettingsGroup
  const ALL: Group[] = ['assistente', 'avisos', 'modelos', 'limite', 'pessoas', 'acesso']
  const groups = $derived(app.owns ? ALL : ALL.filter((name) => SHARED_GROUPS.includes(name)))

  const settings = $derived(app.settings)
  const asked = $derived(app.route.page === 'settings' ? app.route.group : undefined)
  // Where the card of a group of the advanced screens lives on these.
  const group = $derived(groups.find((name) => name === (asked === 'backup' ? 'acesso' : asked)))
  /** With room beside the list, the first group shows until another is chosen. */
  const shown = $derived(group ?? (narrow.current ? undefined : groups[0]))

  // A sign-in finishes in another tab, and only the server knows.
  const before = untrack(() => workspace.connectorsRev)
  $effect(() => {
    if (workspace.connectorsRev !== before) untrack(() => void app.change({ type: 'settings' }).catch(() => {}))
  })
</script>

{#snippet content(name: Group)}
  {#if name === 'assistente'}
    <div class="flex min-w-0 flex-col gap-6">
      {#if app.owns && app.assistant}<AssistantForm assistant={app.assistant} />{/if}
      <div class="rounded-[20px] bg-field p-4.5"><ModeSwitch /></div>
    </div>
  {:else if settings}
    <div class="flex max-w-140 flex-col gap-3.5">
      {#if name === 'avisos'}
        {#if app.owns}<NoticesCard notices={settings.notices} wanted={false} />{/if}
        <PlacesCard notices={settings.notices} sessions={settings.sessions} />
        <InstallCard />
      {:else if name === 'modelos'}
        <EngineList {settings} plain />
      {:else if name === 'limite'}
        <SpendLimitCard limit={settings.limitUsd} used={workspace.spend?.usedUsd ?? 0} estimated={workspace.spend?.estimated} wanted={false} />
      {:else if name === 'acesso'}
        <AccessCard sessions={settings.sessions} terminal={settings.terminal} wanted={false} />
        {#if app.owns}<BackupCard backup={settings.backup} wanted={false} />{/if}
        <ThemeCard />
        <LanguageCard />
      {/if}
    </div>
  {/if}
{/snippet}

{#if shown === 'pessoas'}
  {#await peoplePage() then { default: PeoplePage }}<PeoplePage {workspace} />{/await}
{:else}
  <SectionPage
    title={narrow.current && group ? t.plain.groups[group] : t.settings}
    back={narrow.current ? (group ? SETTINGS : MORE) : undefined}
  >
    {#if loading.failure}<Alert>{loading.failure}</Alert>{/if}
    {#if !settings && loading.busy}<Spinner label={t.settingsPage.loading} />{/if}
    {#if narrow.current}
      {#if group}
        {@render content(group)}
      {:else}
        <ul class="flex flex-col rounded-3xl surface">
          {#each groups as name (name)}
            <li><LinkRow href={settingsHref(name)} {...groupLooks[name]} title={t.plain.groups[name]} /></li>
          {/each}
        </ul>
      {/if}
    {:else}
      <div class="flex gap-9">
        <nav class="w-58 flex-none" aria-label={t.settings}>
          <ul class="flex flex-col gap-1">
            {#each groups as name (name)}
              <li>
                <a
                  class={['flex h-12 items-center gap-3 rounded-2xl px-3.5 font-medium', name === shown ? 'bg-field' : 'text-muted hover:text-ink']}
                  href={settingsHref(name)}
                  aria-current={name === shown ? 'page' : undefined}
                >
                  <Icon name={groupLooks[name].icon} />{t.plain.groups[name]}
                </a>
              </li>
            {/each}
          </ul>
        </nav>
        <div class="min-w-0 flex-1">{#if shown}{@render content(shown)}{/if}</div>
      </div>
    {/if}
  </SectionPage>
{/if}
