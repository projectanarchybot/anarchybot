<script module lang="ts">
  import { later } from '../lib/lazy'

  // Only for who has people to live with, who may never open it.
  const peoplePage = later(() => import('../people/PeoplePage.svelte'))
</script>

<script lang="ts">
  import { computerSaid } from '../lib/computer'
  import HelpRow from '../help/HelpRow.svelte'
  import { untrack } from 'svelte'
  import AnywhereCard from '../anywhere/AnywhereCard.svelte'
  import ServersCard from '../anywhere/ServersCard.svelte'
  import AppsCard from '../care/AppsCard.svelte'
  import CheckupCard from '../care/CheckupCard.svelte'
  import LinkCard from '../care/LinkCard.svelte'
  import { Looked, provideLooked } from '../care/looked.svelte'
  import AloneCard from '../care/AloneCard.svelte'
  import ServerCard from '../care/ServerCard.svelte'
  import SpaceCard from '../care/SpaceCard.svelte'
  import { narrow, useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import type { Workspace } from '../lib/protocol'
  import { APPS, SETTINGS, settingsHref, type SettingsGroup } from '../lib/route'
  import { t } from '../lib/page-texts'
  import DeedsCard from '../deeds/DeedsCard.svelte'
  import SectionPage from '../SectionPage.svelte'
  import Alert from '../ui/Alert.svelte'
  import LinkRow from '../ui/LinkRow.svelte'
  import Spinner from '../ui/Spinner.svelte'
  import AccessCard from './AccessCard.svelte'
  import AccountCard from './AccountCard.svelte'
  import EntriesCard from './EntriesCard.svelte'
  import ExtensionCard from './ExtensionCard.svelte'
  import { extensionStore } from './extensionStore'
  import BackgroundCard from './BackgroundCard.svelte'
  import BackupCard from './BackupCard.svelte'
  import CopiesCard from './CopiesCard.svelte'
  import DefaultsCard from './general/DefaultsCard.svelte'
  import { GeneralSettings } from './general/general.svelte'
  import PaceCard from './general/PaceCard.svelte'
  import ProgramCard from './general/ProgramCard.svelte'
  import RunningCard from './general/RunningCard.svelte'
  import ServerNameCard from './general/ServerNameCard.svelte'
  import TimeCard from './general/TimeCard.svelte'
  import GroupList from './GroupList.svelte'
  import DataCard from '../sites/DataCard.svelte'
  import PasswordsCard from '../sites/PasswordsCard.svelte'
  import { ADVANCED_GROUPS, connectorsStand, groupLooks, hasGroup } from './groups'
  import InstallCard from './InstallCard.svelte'
  import LanguageCard from './LanguageCard.svelte'
  import LeavingCard from './LeavingCard.svelte'
  import ModeCard from './ModeCard.svelte'
  import WayCard from './WayCard.svelte'
  import AccountsCard from './AccountsCard.svelte'
  import NoticesCard from './NoticesCard.svelte'
  import OfferCard from './OfferCard.svelte'
  import PlacesCard from './PlacesCard.svelte'
  import LoginsCard from './LoginsCard.svelte'
  import NotesCard from '../ties/NotesCard.svelte'
  import TellCard from '../ties/TellCard.svelte'
  import ProfilesCard from './ProfilesCard.svelte'
  import ReportsCard from './ReportsCard.svelte'
  import RulesCard from './RulesCard.svelte'
  import SettingsSearch from './SettingsSearch.svelte'
  import ServicesCard from './ServicesCard.svelte'
  import ToolsCard from './ToolsCard.svelte'
  import SpendLimitCard from './SpendLimitCard.svelte'
  import StandingCard from './StandingCard.svelte'
  import ThemeCard from './ThemeCard.svelte'
  import TightCard from './TightCard.svelte'
  import VaultCard from './VaultCard.svelte'
  import VoiceCard from './VoiceCard.svelte'
  import WaitCard from './WaitCard.svelte'
  import OutCard from './OutCard.svelte'
  import YouCard from './YouCard.svelte'

  type Props = { workspace: Workspace }
  let { workspace }: Props = $props()

  const app = useApp()
  const computer = $derived(computerSaid(app.workspace))
  const loading = new Asking()
  const general = new GeneralSettings()
  provideLooked(new Looked())
  // What changed in another tab since the last visit is seen too.
  void loading.run(() => app.change({ type: 'settings' }))

  // A sign-in finishes in another tab, and only the server knows.
  const before = untrack(() => workspace.connectorsRev)
  $effect(() => {
    // A refusal is already logged by the connection.
    if (workspace.connectorsRev !== before) untrack(() => void app.change({ type: 'settings' }).catch(() => {}))
  })

  const settings = $derived(app.settings)
  const group = $derived(app.route.page === 'settings' ? app.route.group : undefined)
  const used = $derived(workspace.spend?.usedUsd ?? 0)
  const estimated = $derived(workspace.spend?.estimated)
  const alone = $derived(narrow.current ? group : undefined)
</script>

{#snippet card(name: SettingsGroup)}
  <!-- The backup is the owner's; old conversations are each person's own, so others have only those. -->
  {#if name === 'backup' && settings && !app.owns && app.participates}
    <LeavingCard wanted={group === name} bin />
  {:else if settings && hasGroup(app, name) && (app.advanced || !ADVANCED_GROUPS.includes(name) || group === name)}
    {#if name === 'modelos'}
      <AccountsCard {settings} wanted={group === name} />
    {:else if name === 'servicos'}
      <ServicesCard providers={settings.providers} wanted={group === name} />
    {:else if name === 'ferramentas'}
      <ToolsCard wanted={group === name} />
    {:else if name === 'limite'}
      <SpendLimitCard limit={settings.limitUsd} dayLimit={settings.dayLimitUsd} {used} {estimated} wanted={group === name} />
      <TightCard {settings} {workspace} />
    {:else if name === 'avisos'}
      {#if app.owns}<NoticesCard notices={settings.notices} wanted={group === name} />{/if}
      <!-- With no bot there is nobody to offer anything. -->
      {#if app.participates && app.assistantId}<OfferCard />{/if}
      <PlacesCard notices={settings.notices} sessions={settings.sessions} />
      {#if app.participates}<TellCard />{/if}
      <InstallCard />
    {:else if name === 'conectores'}
      <!-- The connectors are kept in the store: this leads there. -->
      {const stand = $derived(connectorsStand(settings.connectors))}
      <div class="flex-none rounded-3xl surface">
        <LinkRow href={settingsHref(name)} {...groupLooks[name]} title={t.settingsPage.groups[name]} note={stand.note} count={stand.broken} />
      </div>
    {:else if name === 'cofre'}
      <VaultCard secrets={settings.secrets} agents={workspace.agents} wanted={group === name} />
    {:else if name === 'senhas'}
      <PasswordsCard wanted={group === name} />
      {#if workspace.browser}
        <ProfilesCard />
        <LoginsCard />
      {/if}
    {:else if name === 'dados'}
      <DataCard wanted={group === name} />
      {#if app.owns}<NotesCard />{/if}
    {:else if name === 'backup'}
      <BackupCard backup={settings.backup} wanted={group === name} />
      <LeavingCard />
      {#if app.owns}<CopiesCard />{/if}
      <SpaceCard />
    {:else if name === 'confianca'}
      <StandingCard wanted={group === name} />
      <WaitCard />
    {:else if name === 'lugar'}
      <AnywhereCard wanted={group === name} />
      <ServersCard />
    {:else}
      <AccessCard sessions={settings.sessions} terminal={settings.terminal} linkCards={settings.linkCards} wanted={group === name} />
      <EntriesCard />
      <LinkCard />
      <!-- Who only watches has no bot to give a tab to. -->
      {#if extensionStore(app)}<ExtensionCard store={extensionStore(app) ?? ''} />{/if}
      {#if app.owns}
        <AppsCard />
      {:else}
        <!-- Who has no "Usar de qualquer lugar" keeps their servers beside their devices. -->
        <ServersCard />
        <AccountCard />
      {/if}
    {/if}
  {/if}
{/snippet}

{#snippet time()}
  {#if general.now}<TimeCard {general} time={general.now.time} />{/if}
{/snippet}

{#snippet defaults()}
  {#if app.advanced && general.now?.defaults}<DefaultsCard {general} defaults={general.now.defaults} {workspace} />{/if}
{/snippet}

{#snippet pace()}
  {#if general.now?.pace}<PaceCard {general} state={general.now.pace} />{/if}
{/snippet}

{#snippet program()}
  {#if app.owns}<ServerCard {general} /><AloneCard {general} />{/if}
  {#if app.manages}<ServerNameCard />{/if}
  {#if general.now?.program || general.now?.map}
    <ProgramCard {general} program={general.now.program} map={general.now.map} />
  {/if}
  {#if general.now?.program}
    <RunningCard {general} running={general.now.running ?? []} />
  {/if}
{/snippet}

{#snippet allGeneral()}
  {@render time()}
  {@render pace()}
  {@render defaults()}
  {@render program()}
{/snippet}

{#snippet kept()}
  {#if !narrow.current}<p class="text-13 text-muted">{t.settingsPage.keptHere(computer.in)}</p>{/if}
{/snippet}

{#if group === 'pessoas' && app.participates}
  {#await peoplePage() then { default: PeoplePage }}<PeoplePage {workspace} />{/await}
{:else}
  <SectionPage
    title={alone ? t.settingsPage.groups[alone] : t.settings}
    back={narrow.current ? (alone ? SETTINGS : APPS) : undefined}
    aside={kept}
  >
    {#if loading.failure}<Alert>{loading.failure}</Alert>{/if}
    {#if !settings}
      {#if loading.busy}<Spinner label={t.settingsPage.loading} />{/if}
    {:else if alone}
      <div class="flex flex-col gap-3">{@render card(alone)}</div>
    {:else if narrow.current}
      <div class="flex flex-col gap-3">
        <SettingsSearch />
        <YouCard />{#if app.participates}<OutCard />{/if}<ModeCard /><GroupList {settings} {used} {estimated} general={allGeneral} />
        {#if app.manages}<ReportsCard />{/if}
        <WayCard />
      </div>
    {:else}
      <SettingsSearch />
      <div class="grid grid-cols-[repeat(auto-fill,minmax(280px,1fr))] items-start gap-3.5">
        <div class="flex flex-col gap-3.5">
          <YouCard />
          {#if app.participates}<OutCard />{/if}
          {@render card('modelos')}
          {@render defaults()}
          {@render card('servicos')}
          {@render card('ferramentas')}
          {@render card('conectores')}
          <LanguageCard />
          {@render time()}
          <VoiceCard />
          <WayCard />
        </div>
        <div class="flex flex-col gap-3.5">
          {@render card('avisos')}
          {@render card('limite')}
          {@render pace()}
          {@render card('cofre')}
          {@render card('senhas')}
          {@render card('dados')}
          <RulesCard />
          <DeedsCard />
        </div>
        <div class="flex flex-col gap-3.5">
          <ThemeCard />
          <BackgroundCard />
          <ModeCard />
          {@render program()}
          {@render card('backup')}
          {#if app.participates}
            <div class="flex-none rounded-3xl surface">
              <LinkRow href={settingsHref('pessoas')} {...groupLooks.pessoas} title={t.settingsPage.groups.pessoas} note={app.manages ? t.people.note : t.divides.title} />
            </div>
          {/if}
          {@render card('acesso')}
          {@render card('confianca')}
          {@render card('lugar')}
          <HelpRow />
          {#if app.manages}<ReportsCard />{/if}
          {#if app.owns}<CheckupCard />{/if}
        </div>
      </div>
    {/if}
  </SectionPage>
{/if}
