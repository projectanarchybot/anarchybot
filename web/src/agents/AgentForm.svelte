<script module lang="ts">
  import { lazy } from '../lib/lazy'

  // Only when a bot is taken elsewhere, or on the page where one is made.
  const takeAlong = lazy(() => import('../sharing/TakeAlong.svelte'))
  const takeTeam = lazy(() => import('../sharing/TakeTeam.svelte'))
  const fromFile = lazy(() => import('../sharing/FromFile.svelte'))
  const siteDialog = lazy(() => import('../ties/SiteDialog.svelte'))
  const visitorsCard = lazy(() => import('../ties/VisitorsCard.svelte'))
  const prepared = lazy(() => import('./prepared'))
</script>

<script lang="ts">
  import { untrack } from 'svelte'
  import { narrow, useApp } from '../lib/app.svelte'
  import { atWork, changeable, choosable } from '../lib/agents'
  import { nameProblem, type NameProblem, newProfile, roleOf, sameProfile } from '../lib/page-agents'
  import { now } from '../lib/clock.svelte'
  import { since } from '../lib/format'
  import type { Persona, Profile, Workspace } from '../lib/protocol'
  import { why } from '../lib/refusal'
  import { agentHref, AGENTS, CHATS, conversationHref, NEW_AGENT_ID, newConversationHref, newId } from '../lib/route'
  import { t } from '../lib/page-texts'
  import Bot from '../ui/Bot.svelte'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import RemoveBot from './RemoveBot.svelte'
  import Field from '../ui/Field.svelte'
  import Icon from '../ui/Icon.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import { more } from '../ui/moreIcons'
  import Segmented from '../ui/Segmented.svelte'
  import Select from '../ui/Select.svelte'
  import Unsaved from '../ui/Unsaved.svelte'
  import DeedsCard from '../deeds/DeedsCard.svelte'
  import MadeTabs from '../live-pages/MadeTabs.svelte'
  import BotRoutines from './BotRoutines.svelte'
  import BotUseCard from './BotUseCard.svelte'
  import LimitCard from './LimitCard.svelte'
  import LookPicker from './LookPicker.svelte'
  import ModelChoice from './ModelChoice.svelte'
  import { offered } from './prepared/offered'
  import ReadyBots from './ReadyBots.svelte'
  import SkillList from './SkillList.svelte'
  import TeamFields from './TeamFields.svelte'
  import ToolList from './ToolList.svelte'
  import TrustCards from './TrustCards.svelte'
  import { TALKS, talkOf, type Talk } from './talk'
  import TalkPicker from './TalkPicker.svelte'
  import VoicePicker from './VoicePicker.svelte'
  import BotMore from '../care/BotMore.svelte'

  /** The page shows one form per agent, made again for another one. */
  type Props = { workspace: Workspace; agentId: string; suggestedName?: string }
  let { workspace, agentId, suggestedName }: Props = $props()

  const app = useApp()

  /** As the server has it, or as a new one starts. */
  let saved = $state.raw<Profile>()
  let draft = $state<Profile>()
  let loadFailure = $state<string>()
  let saveFailure = $state<string>()
  let nameError = $state<NameProblem>()
  let busy = $state(false)
  let justSaved = $state(false)
  let removing = $state(false)
  let taking = $state(false)
  let takingTeam = $state(false)
  let atSite = $state(false)
  /** What was opened to prepare the bot; `ask` takes the place of the page of a new one. */
  let preparing = $state<'ask' | 'try' | 'study' | 'carer'>()
  /** What an offer already said the new bot is for. */
  let job = $state('')
  /** How the assistant talks with this person, which is of the person and not of the bot. */
  let persona = $state.raw<Persona>()
  let talk = $state<Talk>('warm')

  const isNew = $derived(agentId === NEW_AGENT_ID)
  const agent = $derived(app.agent(agentId))
  const others = $derived(choosable(workspace.agents).filter((other) => other.id !== agentId))
  /** Who can go in one file: the file holds the whole way of a bot, which is for who may change it. */
  const team = $derived(changeable(workspace.agents).filter((one) => !one.retired))
  const working = $derived(atWork(workspace, agentId))
  const assistant = $derived(agentId === app.assistantId)
  /** A bot lent only to be used is not changed, as who only reads changes none. */
  const mayChange = $derived(app.participates && !agent.useOnly)
  const talked = $derived(persona !== undefined && talk !== talkOf(persona))
  const dirty = $derived(saved !== undefined && draft !== undefined && (talked || !sameProfile(draft, saved)))
  const latest = $derived(workspace.conversations.find((one) => one.agentIds.length === 1 && one.agentIds[0] === agentId))
  /** Where leaving leads: the list of agents is only there with everything shown. */
  const back = $derived(app.advanced ? AGENTS : latest ? conversationHref(latest.id) : CHATS)
  const words = $derived(
    app.advanced
      ? { title: t.form.autonomy, names: t.form.autonomyNames, help: t.form.autonomyHelp }
      : { title: t.form.before, names: t.form.beforeNames, help: t.form.beforeHelp },
  )
  const status = $derived.by(() => {
    if (isNew) return t.form.newHint
    if (working) return working.title === undefined ? t.agentState.working : t.form.workingIn(working.title)
    return agent.freeSince === undefined ? t.form.free : t.form.freeSince(since(agent.freeSince, now()))
  })

  /** The part of the page its address asks for comes into sight. */
  function sought(part: HTMLElement) {
    if (app.route.page === 'agents' && app.route.part === part.dataset.part) part.scrollIntoView({ block: 'start' })
  }

  function start(profile: Profile) {
    saved = profile
    draft = structuredClone(profile)
  }

  function load() {
    if (isNew) start(newProfile(workspace, suggestedName))
    else app.ask({ type: 'profile', agentId }).then(start, (error: unknown) => (loadFailure = why(error)))
  }
  load()
  untrack(() => {
    if (agentId !== NEW_AGENT_ID || !offered.job) return
    job = offered.job
    offered.job = ''
    preparing = 'ask'
  })
  $effect(() => {
    if (assistant && !persona) {
      app.ask({ type: 'persona' }).then(
        (told) => {
          persona = told
          talk = talkOf(told)
        },
        () => {},
      )
    }
  })
  // The connectors to choose among. Without them the form still works.
  app.change({ type: 'settings' }).catch(() => {})

  async function save() {
    if (!draft || busy) return
    draft.name = draft.name.trim()
    nameError = nameProblem(draft.name, workspace.agents, agentId)
    if (nameError) return
    const profile = $state.snapshot(draft)
    if (isNew && !app.advanced && profile.role === '') profile.role = roleOf(profile.instructions)
    const id = isNew ? newId() : agentId
    busy = true
    saveFailure = undefined
    try {
      await app.ask({ type: isNew ? 'createAgent' : 'updateAgent', agentId: id, profile })
      if (persona && talked) {
        const next = { ...persona, ...TALKS[talk] }
        await app.ask({ type: 'setPersona', persona: next })
        persona = next
      }
      saved = profile
      justSaved = true
      if (isNew) location.replace(agentHref(id))
    } catch (error) {
      saveFailure = why(error)
    }
    busy = false
  }

  async function remove() {
    removing = false
    try {
      await app.ask({ type: 'removeAgent', agentId })
      // Nothing left to keep from being lost.
      saved = draft && $state.snapshot(draft)
      location.replace(app.advanced ? AGENTS : CHATS)
    } catch (error) {
      saveFailure = why(error)
    }
  }
</script>

{#snippet talkTo()}
  <a class="flex h-11 flex-none items-center gap-2 rounded-full bg-strong px-4.5 font-medium text-on-strong" href={latest ? conversationHref(latest.id) : newConversationHref(agentId)}>
    <Icon name="messageCircle" size={16} />{t.form.talkToIt}
  </a>
{/snippet}

{#snippet saveButton()}
  <Button look="strong" class="h-11 px-5" type="submit" aria-busy={busy}>{t.form.save}</Button>
{/snippet}

<main class="flex h-full min-w-0 flex-1 flex-col mid:overflow-hidden mid:rounded-[24px] mid:surface">
  {#if draft && preparing === 'ask'}
    <header class="flex flex-none items-center gap-2.5 max-mid:px-3 max-mid:py-2 mid:h-19 mid:px-6">
      <IconButton icon={more.arrowLeft} label={t.back} size={44} iconSize={20} onclick={() => (preparing = undefined)} />
      <!-- A phone has no room for it beside the way out: the card says whose questions these are. -->
      <h1 class="min-w-0 flex-1 truncate text-18 font-semibold max-mid:sr-only">{t.prepared.ask}</h1>
      <span class="flex-1 mid:hidden"></span>
      <Button look="quiet" class="h-11 px-3" onclick={() => (preparing = undefined)}>{t.prepared.write}</Button>
    </header>
    <div class="min-h-0 flex-1 overflow-y-auto pb-7 max-mid:px-4 mid:px-8">
      {#await prepared() then { PrepareScene }}
        <PrepareScene
          bot={draft}
          {job}
          onstart={(instructions) => {
            draft!.instructions = instructions
            preparing = undefined
          }}
        />
      {/await}
    </div>
  {:else if draft}
    <form
      class="flex min-h-0 flex-1 flex-col"
      novalidate
      oninput={() => (justSaved = false)}
      onsubmit={(event) => {
        event.preventDefault()
        void save()
      }}
    >
      <header class="flex flex-none items-center gap-2.5 max-mid:px-3 max-mid:py-2 mid:h-19 mid:px-6">
        <IconButton icon={more.arrowLeft} label={t.back} size={44} iconSize={20} href={back} />
        <!-- A phone says the name under the header, beside the face. -->
        {#if narrow.current}<span class="flex-1"></span>{:else}<h1 class="min-w-0 flex-1 truncate text-18 font-semibold">{saved?.name || t.form.newAgent}</h1>{/if}
        {#if app.participates && !isNew}{@render talkTo()}{/if}
        {#if mayChange && !isNew}
          <BotMore
            {agent}
            main={assistant}
            first={[
              { name: t.sharing.duplicate, chosen: () => (taking = true) },
              { name: t.sharing.download, chosen: () => (taking = true) },
              ...(team.length > 1 ? [{ name: t.sharing.team, chosen: () => (takingTeam = true) }] : []),
              { name: t.ties.site.title, chosen: () => (atSite = true) },
              // Both read the memory of a project.
              ...(workspace.project
                ? [
                    { name: t.prepared.try, chosen: () => (preparing = 'try') },
                    { name: t.prepared.study, chosen: () => (preparing = 'study') },
                  ]
                : []),
              ...((workspace.people?.length ?? 0) > 1 ? [{ name: t.prepared.carer, chosen: () => (preparing = 'carer') }] : []),
            ]}
            onretired={() => location.replace(app.advanced ? AGENTS : CHATS)}
          />
        {/if}
        {#if mayChange && narrow.current}{@render saveButton()}{/if}
      </header>
      {#if !isNew}<MadeTabs {agentId} shown="profile" />{/if}

      <div class="@container flex min-h-0 flex-1 flex-col gap-3.5 overflow-y-auto pb-7 max-mid:px-4 mid:px-8">
        {#if narrow.current}
          <div class="flex flex-none items-center gap-4 py-2">
            <Bot agent={draft} size={64} state={isNew ? undefined : app.stateOf(agentId)} />
            <div class="min-w-0 flex-1">
              <h2 class="truncate text-28 font-semibold">{draft.name || t.form.newAgent}</h2>
              <p class="truncate text-muted">{isNew ? t.form.newHint : draft.role}</p>
            </div>
          </div>
        {/if}
        {#if saveFailure !== undefined}
          <Alert>{t.form.notSaved} {saveFailure}</Alert>
        {/if}
        {#if isNew && app.participates}
          {#await fromFile() then { default: FromFile }}<FromFile elsewhere />{/await}
        {/if}
        {#if isNew && app.participates}
          <Button class="h-11 flex-none self-start px-4" onclick={() => (preparing = 'ask')}>{t.prepared.ask}</Button>
        {/if}

        <fieldset class="contents" disabled={!mayChange}>
        <div class="flex flex-none flex-col gap-8 @min-[760px]:flex-1 @min-[760px]:flex-row">
          <div class="flex min-w-0 flex-col gap-4.5 @min-[760px]:w-105 @min-[760px]:flex-none">
            <section class="flex flex-col items-center gap-4.5 rounded-[28px] bg-field p-6 max-mid:p-4">
              <Bot agent={draft} size={148} state="listening" />
              <LookPicker bind:shape={draft.shape} bind:color={draft.color} />
            </section>
            <Field label={t.form.name} error={nameError && t.form.nameProblem[nameError]}>
              {#snippet children(field)}
                <input class="control h-12 max-mid:text-16" autocomplete="off" {...field} bind:value={draft!.name} oninput={() => (nameError = undefined)} />
              {/snippet}
            </Field>
            {#if app.advanced}
              <Field label={t.form.role}>
                {#snippet children(field)}
                  <input class="control h-12 max-mid:text-16" autocomplete="off" placeholder={t.form.rolePlaceholder} {...field} bind:value={draft!.role} />
                {/snippet}
              </Field>
            {/if}
            <div class="flex flex-col gap-2" data-part="instructions" {@attach sought}>
              <h3 class="font-medium" id="instructions">{app.advanced ? t.form.instructions : t.form.does}</h3>
              <textarea
                class="control min-h-22 resize-y py-3.5 max-mid:text-16"
                aria-labelledby="instructions"
                aria-describedby="instructions-help"
                placeholder={t.form.instructionsPlaceholder}
                bind:value={draft.instructions}
              ></textarea>
              <p class="text-13 text-muted" id="instructions-help">{t.form.doesHelp}</p>
            </div>
            {#if persona}
              <div class="flex flex-col gap-2">
                <h3 class="font-medium">{t.form.talk}</h3>
                <TalkPicker bind:talk />
              </div>
            {/if}
            {#if workspace.voice === 'on'}
              <div class="flex flex-col gap-2">
                <h3 class="font-medium">{t.form.voice}</h3>
                <VoicePicker voice={draft.voice ?? 'eve'} onchoose={(voice) => (draft!.voice = voice)} />
              </div>
            {/if}
          </div>

          <div class="flex min-w-0 flex-1 flex-col gap-3.5">
            <section class="card gap-2.5! rounded-3xl!" data-part="autonomy" {@attach sought}>
              <h3 class="text-16 font-semibold">{words.title}</h3>
              <Segmented
                label={words.title}
                fill
                wraps
                options={(['read', 'careful', 'ask', 'act'] as const).map((value) => ({ value, label: words.names[value] }))}
                bind:value={draft.autonomy}
              />
              <p class="text-13 text-muted">{words.help[draft.autonomy]}</p>
            </section>
            {#if !isNew}
              <TrustCards
                {agentId}
                autonomy={draft.autonomy}
                connectors={(app.settings?.connectors ?? []).filter(({ id }) => draft!.tools.connectors.includes(id))}
                browses={draft.tools.browser || draft.tools.web}
              />
            {/if}
            <!-- What a bot does with one of the store is chosen on the page of the service. -->
            <ToolList bind:tools={draft.tools} connectors={(app.settings?.connectors ?? []).filter((one) => one.service === undefined)} />
            {#if !isNew && workspace.people}
              <BotUseCard {workspace} {agentId} name={saved?.name || agent.name} />
            {/if}
            {#if !isNew}
              <div data-part="routines" {@attach sought}><BotRoutines {agentId} /></div>
              {#if mayChange}
                <div class="empty:hidden" data-part="visitantes" {@attach sought}>
                  {#await visitorsCard() then { default: VisitorsCard }}<VisitorsCard {agentId} name={agent.name} />{/await}
                </div>
              {/if}
              <DeedsCard {agentId} />
            {/if}
            {#if app.advanced}
              <section class="card gap-3!" data-part="model" {@attach sought}>
                <h3 class="text-15 font-semibold">{t.form.model}</h3>
                <ModelChoice {workspace} bind:engine={draft.engine} bind:model={draft.model} />
                <Select icon="folder" aria-label={t.form.folder} value={draft.folder ?? ''} onchoose={(folder) => (draft!.folder = folder || undefined)}>
                  <option value="">{t.form.projectFolder}</option>
                  {#each new Set([...workspace.projects.map((project) => project.path), ...(draft.folder ? [draft.folder] : [])]) as path (path)}
                    <option value={path}>{path}</option>
                  {/each}
                </Select>
                <p class="text-13 text-muted">{status}</p>
              </section>
              {#if app.owns}
                <LimitCard bind:limit={draft.limitUsd} spent={isNew ? 0 : (agent.spentUsd ?? 0)} estimated={!isNew && agent.spentEstimated} unpriced={draft.model.startsWith('@')} />
              {/if}
              <div class="empty:hidden" data-part="skills" {@attach sought}><SkillList {workspace} bind:chosen={draft.tools.skills} /></div>
              <section class="card gap-2.5!">
                <h3 class="text-15 font-semibold">{t.team.title}</h3>
                <TeamFields team={draft.team} {others} onchange={(team) => (draft!.team = team)} />
              </section>
            {/if}
            {#if isNew && app.participates}<ReadyBots {workspace} />{/if}
            <span class="flex-1"></span>
            <div class="flex flex-wrap items-center justify-end gap-2">
              <span class="text-13 text-muted" role="status">{justSaved && !dirty ? t.form.saved : ''}</span>
              {#if mayChange && !isNew}
                <Button look="quiet" class="h-11 px-4" onclick={() => (removing = true)}>{t.form.removeConfirm(agent.name)}</Button>
              {/if}
              {#if mayChange && !narrow.current}{@render saveButton()}{/if}
            </div>
          </div>
        </div>
        </fieldset>
      </div>
    </form>
  {:else if loadFailure !== undefined}
    <div class="flex flex-col items-start gap-3 p-7">
      {#if narrow.current}<IconButton icon="chevronLeft" label={t.back} size={44} iconSize={22} href={back} />{/if}
      <Alert>{t.form.notLoaded} {loadFailure}</Alert>
    </div>
  {/if}
</main>

{#if taking}
  {#await takeAlong() then { default: TakeAlong }}
    <TakeAlong {agentId} name={agent.name} onclose={() => (taking = false)} />
  {/await}
{/if}
{#if takingTeam}
  {#await takeTeam() then { default: TakeTeam }}
    <TakeTeam {team} onclose={() => (takingTeam = false)} />
  {/await}
{/if}
{#if atSite}
  {#await siteDialog() then { default: SiteDialog }}
    <SiteDialog {agentId} name={agent.name} onclose={() => (atSite = false)} />
  {/await}
{/if}
{#if preparing && preparing !== 'ask'}
  {#await prepared() then { TrialsDialog, StudyDialog, CarerDialog }}
    {#if preparing === 'try'}
      <TrialsDialog {agentId} name={agent.name} projectId={workspace.project!.id} onclose={() => (preparing = undefined)} />
    {:else if preparing === 'study'}
      <StudyDialog {agentId} name={agent.name} projectId={workspace.project!.id} onclose={() => (preparing = undefined)} />
    {:else if preparing === 'carer'}
      <CarerDialog {agentId} onclose={() => (preparing = undefined)} />
    {/if}
  {/await}
{/if}
{#if removing}
  <RemoveBot name={agent.name} onconfirm={() => void remove()} oncancel={() => (removing = false)} />
{/if}
<Unsaved {dirty} />
