<script lang="ts">
  import { narrow, useApp } from '../lib/app.svelte'
  import { atWork, nameProblem, newProfile, sameProfile, type NameProblem } from '../lib/agents'
  import { now } from '../lib/clock.svelte'
  import { since } from '../lib/format'
  import type { Profile, ProviderModels, Workspace } from '../lib/protocol'
  import { why } from '../lib/refusal'
  import { agentHref, AGENTS, NEW_AGENT_ID, newId } from '../lib/route'
  import { t } from '../lib/page-texts'
  import { engineOptions } from '../lib/texts'
  import AgentBadge from '../ui/AgentBadge.svelte'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Confirm from '../ui/Confirm.svelte'
  import Field from '../ui/Field.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import Segmented from '../ui/Segmented.svelte'
  import Select from '../ui/Select.svelte'
  import Unsaved from '../ui/Unsaved.svelte'
  import LimitCard from './LimitCard.svelte'
  import LookPicker from './LookPicker.svelte'
  import ToolList from './ToolList.svelte'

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

  const isNew = $derived(agentId === NEW_AGENT_ID)
  const agent = $derived(app.agent(agentId))
  const working = $derived(atWork(workspace, agentId))
  /** The models of the services run through Codex. */
  const services = $derived(draft?.engine === 'codex' ? (workspace.models.providers ?? []) : [])
  const listed = $derived(services.flatMap((service) => service.models.map((model) => serviceModel(service, model))))
  const dirty = $derived(saved !== undefined && draft !== undefined && !sameProfile(draft, saved))
  const status = $derived.by(() => {
    if (isNew) return t.form.newHint
    if (working) return working.title === undefined ? t.agentState.working : t.form.workingIn(working.title)
    return agent.freeSince === undefined ? t.form.free : t.form.freeSince(since(agent.freeSince, now()))
  })

  /** How a model of a service is told apart from those of the tool. */
  function serviceModel({ id }: ProviderModels, model: string): string {
    return `@${id}:${model}`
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
  // The connectors to choose among. Without them the form still works.
  app.change({ type: 'settings' }).catch(() => {})

  async function save() {
    if (!draft || busy) return
    draft.name = draft.name.trim()
    nameError = nameProblem(draft.name, workspace.agents, agentId)
    if (nameError) return
    const profile = $state.snapshot(draft)
    const id = isNew ? newId() : agentId
    busy = true
    saveFailure = undefined
    try {
      await app.ask({ type: isNew ? 'createAgent' : 'updateAgent', agentId: id, profile })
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
      location.replace(AGENTS)
    } catch (error) {
      saveFailure = why(error)
    }
  }
</script>

{#snippet identity(profile: Profile, size: number)}
  <AgentBadge agent={profile} {size} />
  <div class="min-w-0 flex-1">
    <h2 class="truncate text-28 font-semibold">{profile.name || t.form.newAgent}</h2>
    <p class="truncate text-muted">{narrow.current && !isNew ? profile.role : status}</p>
  </div>
{/snippet}

<main class="flex h-full min-w-0 flex-1 flex-col mid:overflow-hidden mid:rounded-[24px] mid:surface">
  {#if draft}
    <form
      class="flex min-h-0 flex-1 flex-col"
      novalidate
      oninput={() => (justSaved = false)}
      onsubmit={(event) => {
        event.preventDefault()
        void save()
      }}
    >
      <header class="flex flex-none items-center gap-4 max-mid:gap-2.5 max-mid:px-3 max-mid:py-2 mid:h-26 mid:px-7">
        {#if narrow.current}
          <IconButton icon="chevronLeft" label={t.back} size={44} iconSize={22} href={AGENTS} />
          <span class="flex-1"></span>
        {:else}
          {@render identity(draft, 60)}
        {/if}
        <span class="text-13 text-muted" role="status">{justSaved && !dirty ? t.form.saved : ''}</span>
        {#if !narrow.current && !isNew}<Button look="quiet" onclick={() => (removing = true)}>{t.remove}</Button>{/if}
        <Button look="strong" class="h-10 px-4.5 max-mid:h-11" type="submit" aria-busy={busy}>{t.form.save}</Button>
      </header>

      <div class="@container flex min-h-0 flex-1 flex-col gap-3.5 overflow-y-auto pb-6 max-mid:px-4 mid:px-7">
        {#if narrow.current}
          <div class="flex flex-none items-center gap-4 py-2">{@render identity(draft, 64)}</div>
        {/if}
        {#if saveFailure !== undefined}
          <Alert>{t.form.notSaved} {saveFailure}</Alert>
        {/if}

        <div class="flex flex-none flex-col gap-3.5 @min-[640px]:flex-1 @min-[640px]:flex-row">
          <div class="flex min-w-0 flex-1 flex-col gap-3.5">
            <section class="card">
              <Field label={t.form.name} error={nameError && t.form.nameProblem[nameError]}>
                {#snippet children(field)}
                  <input class="control h-12 max-mid:text-16" autocomplete="off" {...field} bind:value={draft!.name} oninput={() => (nameError = undefined)} />
                {/snippet}
              </Field>
              <Field label={t.form.role}>
                {#snippet children(field)}
                  <input class="control h-12 max-mid:text-16" autocomplete="off" placeholder={t.form.rolePlaceholder} {...field} bind:value={draft!.role} />
                {/snippet}
              </Field>
              <LookPicker bind:shape={draft.shape} bind:color={draft.color} />
            </section>
            <section class="card flex-1">
              <h3 class="text-15 font-semibold" id="instructions">{t.form.instructions}</h3>
              <textarea
                class="control min-h-40 flex-1 resize-none py-3.5 max-mid:text-16"
                aria-labelledby="instructions"
                placeholder={t.form.instructionsPlaceholder}
                bind:value={draft.instructions}
              ></textarea>
            </section>
            <LimitCard bind:limit={draft.limitUsd} spent={isNew ? 0 : (agent.spentUsd ?? 0)} estimated={!isNew && agent.spentEstimated} unpriced={draft.model.startsWith('@')} />
          </div>

          <div class="flex min-w-0 flex-1 flex-col gap-3.5">
            <section class="card gap-3!">
              <h3 class="text-15 font-semibold">{t.form.model}</h3>
              <Segmented
                label={t.form.engine}
                fill
                options={engineOptions}
                bind:value={
                  () => draft!.engine,
                  (engine) => {
                    draft!.engine = engine
                    // A model belongs to one program.
                    draft!.model = workspace.models[engine][0] ?? ''
                  }
                }
              />
              <Select aria-label={t.form.model} value={draft.model} onchoose={(model) => (draft!.model = model)}>
                {#each new Set([...workspace.models[draft.engine], ...(listed.includes(draft.model) ? [] : [draft.model])]) as model (model)}
                  <option value={model}>{model}</option>
                {/each}
                {#each services as service (service.id)}
                  <optgroup label={service.name}>
                    {#each service.models as model (model)}
                      <option value={serviceModel(service, model)}>{model}</option>
                    {/each}
                  </optgroup>
                {/each}
              </Select>
              <Select icon="folder" aria-label={t.form.folder} value={draft.folder ?? ''} onchoose={(folder) => (draft!.folder = folder || undefined)}>
                <option value="">{t.form.projectFolder}</option>
                {#each new Set([...workspace.projects.map((project) => project.path), ...(draft.folder ? [draft.folder] : [])]) as path (path)}
                  <option value={path}>{path}</option>
                {/each}
              </Select>
            </section>
            <section class="card gap-3!">
              <h3 class="text-15 font-semibold">{t.form.autonomy}</h3>
              <Segmented
                label={t.form.autonomy}
                fill
                options={(['read', 'ask', 'act'] as const).map((value) => ({ value, label: t.form.autonomyNames[value] }))}
                bind:value={draft.autonomy}
              />
              <p class="text-13 text-muted">{t.form.autonomyHelp[draft.autonomy]}</p>
            </section>
            <ToolList bind:tools={draft.tools} connectors={app.settings?.connectors ?? []} />
            {#if narrow.current && !isNew}
              <Button look="danger" class="h-12 px-4.5" onclick={() => (removing = true)}>{t.form.removeConfirm(agent.name)}</Button>
            {/if}
          </div>
        </div>
      </div>
    </form>
  {:else if loadFailure !== undefined}
    <div class="flex flex-col items-start gap-3 p-7">
      {#if narrow.current}<IconButton icon="chevronLeft" label={t.back} size={44} iconSize={22} href={AGENTS} />{/if}
      <Alert>{t.form.notLoaded} {loadFailure}</Alert>
    </div>
  {/if}
</main>

{#if removing}
  <Confirm
    icon="trash"
    title={t.form.removeTitle(agent.name)}
    text={t.form.removeText}
    confirmLabel={t.form.removeConfirm(agent.name)}
    onconfirm={() => void remove()}
    oncancel={() => (removing = false)}
  />
{/if}
<Unsaved {dirty} />
