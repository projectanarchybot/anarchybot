<script module lang="ts">
  import type { Component } from 'svelte'
  import { later } from '../lib/lazy'
  import type { SettingsSection } from '../lib/route'
  import type { Part } from './sections/part'

  // Only for who has people to live with, who may never open it.
  const peoplePage = later(() => import('../people/PeoplePage.svelte'))

  /** Each section comes when it is first opened. The one of the people is a page of its own. */
  const parts: Record<Exclude<SettingsSection, 'pessoas'>, () => Promise<{ default: Component<Part> }>> = {
    perfil: later(() => import('./sections/Perfil.svelte')),
    aparencia: later(() => import('./sections/Aparencia.svelte')),
    avisos: later(() => import('./sections/Avisos.svelte')),
    sugestoes: later(() => import('./sections/Sugestoes.svelte')),
    permissoes: later(() => import('./sections/Permissoes.svelte')),
    dados: later(() => import('./sections/Dados.svelte')),
    dispositivos: later(() => import('./sections/Dispositivos.svelte')),
    provedores: later(() => import('./sections/Provedores.svelte')),
    bots: later(() => import('./sections/Bots.svelte')),
    servidor: later(() => import('./sections/Servidor.svelte')),
  }
</script>

<script lang="ts">
  import { untrack } from 'svelte'
  import { Looked, provideLooked } from '../care/looked.svelte'
  import { narrow, useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import HelpRow from '../help/HelpRow.svelte'
  import { t } from '../lib/page-texts'
  import type { Workspace } from '../lib/protocol'
  import { APPS, SETTINGS } from '../lib/route'
  import SectionPage from '../SectionPage.svelte'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Spinner from '../ui/Spinner.svelte'
  import { CARDS, hasSection, sectionOf } from './findable'
  import { sought, type Findable } from './finding.svelte'
  import { GeneralSettings } from './general/general.svelte'
  import SectionList from './SectionList.svelte'
  import SectionNav from './SectionNav.svelte'
  import SettingsSearch from './SettingsSearch.svelte'
  import { NoticeTrial } from './trial.svelte'
  import TrialButton from './TrialButton.svelte'

  type Props = { workspace: Workspace }
  let { workspace }: Props = $props()

  const app = useApp()
  let typed = $state('')
  const loading = new Asking()
  const general = new GeneralSettings()
  const trial = new NoticeTrial(app)
  provideLooked(new Looked())
  const load = () => void loading.run(() => app.change({ type: 'settings' }))
  // What changed in another tab since the last visit is seen too.
  load()

  // A sign-in finishes in another tab, and only the server knows.
  const before = untrack(() => workspace.connectorsRev)
  $effect(() => {
    // A refusal is already logged by the connection.
    if (workspace.connectorsRev !== before) untrack(() => void app.change({ type: 'settings' }).catch(() => {}))
  })

  const settings = $derived(app.settings)
  /** The card the address asks for, and the section it is in. */
  const wanted = $derived(app.route.page === 'settings' ? app.route.group : undefined)
  const card = $derived(app.route.page === 'settings' ? app.route.card : undefined)
  const section = $derived(app.route.page === 'settings' ? (app.route.section ?? sectionOfCard(wanted ?? card)) : undefined)
  // The address of a card of the server is looked for as the search looks for one.
  $effect(() => {
    const asked = card
    if (!asked) return
    sought.name = asked
    // Going back from the address takes what it opened with it.
    return () => {
      if (sought.name === asked) sought.name = undefined
    }
  })
  const words = $derived(t.settingsSections)
  function sectionOfCard(name: Findable | undefined) {
    return name && sectionOf(name, app)
  }

  /** A screen reader is told the section it changed to, unless the focus goes to a card in it. */
  const arrive = (title: HTMLElement) => {
    title.tabIndex = -1
    if (!untrack(() => sought.name || card || (wanted && (CARDS[wanted].has?.(app) ?? true)))) title.focus({ preventScroll: true })
  }
</script>

{#snippet state()}
  {#if loading.failure}
    <Alert>{loading.failure}</Alert>
    <Button class="h-11 flex-none self-start px-4.5" onclick={load}>{t.profileYear.again}</Button>
  {/if}
  {#if !settings && loading.busy}<Spinner label={t.settingsPage.loading} />{/if}
{/snippet}

{#snippet part(of: Exclude<SettingsSection, 'pessoas'>)}
  {@render state()}
  {#if settings}
    {#if hasSection(app, of)}
      {#await parts[of]() then { default: Shown }}<Shown {workspace} {settings} {general} {trial} {wanted} />{/await}
    {:else}
      <p class="text-muted">{words.unavailable}</p>
      <a class="font-medium text-blue-ink underline" href={SETTINGS}>{words.toSettings}</a>
    {/if}
  {/if}
{/snippet}

<!-- What a phone keeps beside the title. -->
{#snippet aside()}
  {#if !section}
    <HelpRow look="button" />
  {:else if section === 'avisos' && settings}
    <TrialButton {trial} />
  {/if}
{/snippet}

{#snippet entry()}
  <SettingsSearch class="h-13 rounded-[14px]! bg-field text-16" bind:typed />
  {@render state()}
  {#if settings && !typed.trim()}<SectionList {settings} used={workspace.spend?.usedUsd ?? 0} estimated={workspace.spend?.estimated} {general} />{/if}
{/snippet}

{#if section && !narrow.current}<SectionNav current={section} />{/if}
{#if section === 'pessoas' && app.participates}
  {#await peoplePage() then { default: PeoplePage }}<PeoplePage {workspace} />{/await}
{:else if narrow.current}
  {#key section}
    <SectionPage
      title={section ? words.names[section] : t.settings}
      back={section ? SETTINGS : APPS}
      {aside}
      arrive={section ? arrive : undefined}
    >
      <div class="flex flex-col gap-3">
        {#if section && section !== 'pessoas'}{@render part(section)}{:else if section}<p class="text-muted">{words.unavailable}</p>{:else}{@render entry()}{/if}
      </div>
    </SectionPage>
  {/key}
{:else}
  <main class="min-h-0 min-w-0 flex-1 overflow-y-auto rounded-[24px] surface">
    <div class={['mx-auto flex flex-col gap-4.5 px-7 pt-7 pb-7', section === 'avisos' || section === 'servidor' ? 'max-w-254' : section ? 'max-w-204' : 'max-w-239']}>
      {#if section && section !== 'pessoas'}
        {#key section}
          <header>
            <h1 class="text-28 font-semibold outline-none" {@attach arrive}>{words.names[section]}</h1>
            <p class="text-15 text-muted">{section === 'servidor' ? words.aboutServer(workspace.serverName) : words.about[section]}</p>
          </header>
          {@render part(section)}
        {/key}
      {:else if section}
        <p class="text-muted">{words.unavailable}</p>
      {:else}
        <h1 class="text-28 font-semibold">{t.settings}</h1>
        {@render entry()}
      {/if}
    </div>
  </main>
{/if}
