<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { comingAt } from '../lib/format'
  import { latest } from '../lib/latest.svelte'
  import { effortName, modelGroups, modelKey, offerOf, unhidden, type ModelGroup } from '../lib/page-agents'
  import { t } from '../lib/page-texts'
  import type { Engine, ModelOfRoutine } from '../lib/protocol'
  import { why } from '../lib/refusal'
  import Alert from '../ui/Alert.svelte'
  import BrandMark from '../ui/BrandMark.svelte'
  import { markAt, markOf } from '../ui/brands'
  import Icon from '../ui/Icon.svelte'
  import { more } from '../ui/moreIcons'
  import Segmented from '../ui/Segmented.svelte'
  import SwitchLine from '../ui/SwitchLine.svelte'
  import EffortRuler from './EffortRuler.svelte'

  /**
   * Every model the bot may be given and how hard it may work with it, written to its profile as
   * soon as one is picked. With `own`, it picks instead the model of something else the bot does,
   * and writes nothing.
   */
  type Own = { model?: ModelOfRoutine; onpick: (model?: ModelOfRoutine) => void }
  let { agentId, conversationId, own }: { agentId: string; conversationId?: string; own?: Own } = $props()

  type Choice = { engine: Engine; model: string; effort?: string }
  type Option = ModelGroup['options'][number]

  const app = useApp()
  const name = $props.id()
  const agent = $derived(app.agent(agentId))
  // Asked again with each change of the workspace, so that what another person picks is seen.
  const profile = latest(() => {
    void app.workspace
    const id = agentId
    const picking = own !== undefined
    return async () => (picking ? undefined : app.ask({ type: 'profile', agentId: id }))
  })
  // How the accounts stand is told only to who owns the server.
  if (app.owns) app.change({ type: 'settings' }).catch(() => {})

  /** Picked here, until the server says it holds. */
  let picked = $state<Choice>()
  let failure = $state<string>()
  /** Said when another model left behind the level the person had chosen. */
  let lost = $state<string>()
  const shown = $derived<Choice>(picked ?? { engine: agent.engine, model: agent.model, effort: profile.value?.effort })
  const current = $derived<Choice | undefined>(own ? own.model : shown)
  const offer = $derived(current && offerOf(app.workspace, current.engine, current.model))
  /** The one the person chose while the model takes it, or else the one the bot works at. */
  const level = $derived.by(() => {
    const chosen = current?.effort
    if (chosen !== undefined && offer?.efforts?.includes(chosen)) return chosen
    return (!own && !picked && agent.effort) || offer?.defaultEffort
  })
  const locked = $derived(!app.participates || (!own && (agent.useOnly || !profile.value)))

  /** What stands in the way of the account in use of a program. */
  function standing(engine: Engine) {
    const account = app.settings?.accounts.find((one) => one.chosen && one.engine === engine)
    if (!account) return undefined
    if (!account.account) return { note: t.models.signedOut, left: true }
    return account.resetsAt === undefined ? undefined : { note: t.accounts.resets(comingAt(account.resetsAt, Date.now())), left: false }
  }

  /** The list is being trimmed: every model is shown, each with a switch. */
  let hiding = $state(false)
  // Only what is connected: an account that left stays in the list while the bot still answers with it.
  const connected = $derived(
    (app.workspace ? modelGroups(app.workspace) : []).flatMap((group) => {
      const engine = group.options[0]?.engine
      if (!engine) return []
      const stands = group.own ? standing(engine) : undefined
      // Another service goes by its address, which only who owns the server is told.
      const service = app.settings?.providers.find((one) => one.id === group.id)
      const mark = group.own || engine === 'acp' ? markOf(group.id) : service && markAt(service.address)
      return stands?.left && engine !== agent.engine ? [] : [{ ...group, mark, note: stands?.note }]
    }),
  )

  const groups = $derived(hiding ? connected : unhidden(connected, app.order.models, current ?? shown))

  /** What the names tell of their models, the ones for the hardest work first. */
  const NATURES = [
    [/\b(fable|astra)\b/i, 'hardest'],
    [/\b(opus|pro)\b/i, 'best'],
    [/\b(sonnet|sol)\b/i, 'good'],
    [/\b(haiku|luna|mini)\b/i, 'quick'],
  ] as const
  const rank = (label: string): number => {
    const found = NATURES.findIndex(([names]) => names.test(label))
    return found < 0 ? NATURES.length : found
  }
  /** One that says nothing goes without the line. */
  const nature = (label: string): string | undefined => {
    const found = NATURES[rank(label)]
    return found && t.inside.modelNature[found[1]]
  }

  const isCurrent = (one: Option): boolean => one.engine === current?.engine && one.model === current.model

  /** The group being looked at: the one picked here, or else the one of the model in use. */
  let tab = $state<string>()
  /** The older models are on screen. */
  let others = $state(false)
  const group = $derived(
    groups.find((one) => one.id === tab) ??
      groups.find((one) => one.options.some(isCurrent)) ??
      groups.find((one) => one.options[0]?.engine === shown.engine) ??
      groups[0],
  )
  const older = $derived(hiding ? [] : (group?.options.filter((one) => one.older) ?? []))
  // The one in use is always on screen, older as it may be.
  const today = $derived.by(() => {
    if (!group) return []
    const listed = group.options.filter((one) => hiding || !one.older || (!others && isCurrent(one)))
    // The services of models and the other tools keep their own order.
    return group.own ? listed.toSorted((a, b) => rank(a.label) - rank(b.label)) : listed
  })

  async function choose(change: Partial<Choice>) {
    const choice = { ...shown, ...change }
    picked = choice
    failure = undefined
    lost = undefined
    try {
      await app.ask({ type: 'setModel', agentId, conversationId, ...choice })
      const next = change.model === undefined ? undefined : offerOf(app.workspace, choice.engine, choice.model)
      if (next && choice.effort !== undefined && !next.efforts?.includes(choice.effort)) {
        const now = app.agent(agentId).effort
        lost = now ? t.inside.effortLost(next.name, effortName(choice.effort), effortName(now)) : t.inside.effortNone(next.name)
      }
    } catch (error) {
      failure = why(error)
    }
    // The server told how the bot stands before answering.
    if (picked === choice) picked = undefined
  }

  async function show(option: Option, on: boolean) {
    failure = undefined
    try {
      await app.ask({ type: 'hideModel', model: modelKey(option), hidden: !on })
    } catch (error) {
      failure = why(error)
    }
  }

  function pickModel({ engine, model }: Option) {
    if (!own) return void choose({ engine, model })
    const kept = own.model?.effort
    const takes = kept !== undefined && offerOf(app.workspace, engine, model)?.efforts?.includes(kept)
    own.onpick({ engine, model, ...(takes && { effort: kept }) })
  }

  function pickEffort(effort: string) {
    if (!own) void choose({ effort })
    else if (own.model) own.onpick({ ...own.model, effort })
  }
</script>

<!-- Who may not change the bot sees how it stands; the server refuses them too. -->
<div class="flex min-w-0 flex-col">
  {#if groups.length > 1}
    <Segmented
      label={t.form.engine}
      fill
      options={groups.map((one) => ({ value: one.id, label: one.name }))}
      bind:value={
        () => group?.id ?? '',
        (id) => {
          tab = id
          others = false
        }
      }
    >
      {#snippet lead(id)}
        <!-- With more than three there is only room for the names. -->
        {#if groups.length < 4}<BrandMark src={groups.find((one) => one.id === id)?.mark} size={20} />{/if}
      {/snippet}
    </Segmented>
  {:else if group}
    <h3 class="flex items-center gap-2 px-2.5 pt-3 pb-1 text-13 font-medium text-muted"><BrandMark src={group.mark} size={18} />{group.name}</h3>
  {/if}
  {#if group?.note}<p class="px-3 pt-1.5 text-13 text-muted">{group.note}</p>{/if}
  {#if hiding}
    <p class="px-3 pt-1.5 text-13 text-muted">{t.hiding.note}</p>
    <div class="flex flex-col px-3 pt-0.5">
      {#each today as option (option.model)}
        <SwitchLine name={option.label} get={() => !app.order.models?.includes(modelKey(option))} set={(on) => void show(option, on)} />
      {/each}
    </div>
  {:else}
  <div class="flex flex-col pt-0.5" role="radiogroup" aria-label={t.inside.modelOf(agent.name)}>
    {#if own}{@render choice(t.inside.sameAsBot, undefined, own.model === undefined, () => own.onpick())}{/if}
    {#each today as option (option.model)}
      {@render choice(option.label, nature(option.label), isCurrent(option), () => pickModel(option))}
    {/each}
  </div>
  {/if}
  {#if older.length > 0}
    <button type="button" class="flex h-11 items-center gap-3 rounded-2xl px-3 text-left font-medium hover:bg-field" aria-expanded={others} onclick={() => (others = !others)}>
      <span class="flex-1">{t.inside.otherModels}</span>
      <span class="text-13 font-normal text-muted tabular-nums">{older.length}</span>
      <Icon name={others ? 'chevronDown' : more.chevronRight} size={16} class="text-muted" />
    </button>
    {#if others}
      <div class="flex flex-col" role="radiogroup" aria-label={t.inside.otherModels}>
        {#each older as option (option.model)}
          {@render choice(option.label, nature(option.label), isCurrent(option), () => pickModel(option))}
        {/each}
      </div>
    {/if}
  {/if}
  {#if group}
    <button type="button" class="flex h-11 flex-none items-center rounded-2xl px-3 text-left text-13 text-muted hover:bg-field" onclick={() => (hiding = !hiding)}>
      {hiding ? t.hiding.done : t.hiding.start}
    </button>
  {/if}
  {#if offer?.efforts?.length}
    <hr class="mx-3 my-1.5 border-line" />
    <EffortRuler {offer} {level} disabled={locked} onpick={pickEffort} />
  {/if}
  {#if lost}<p class="px-3 pt-2 text-13 text-orange-ink" role="status">{lost}</p>{/if}
  {#if !own}
    <p class="px-3 pt-2 pb-1.5 text-13 text-muted">{t.inside.modelHolds(agent.name)}</p>
  {/if}
  {#if failure ?? (own ? undefined : profile.failure)}<Alert>{failure ?? profile.failure}</Alert>{/if}
</div>

{#snippet choice(label: string, sub: string | undefined, checked: boolean, chosen: () => void)}
  <label class={['flex min-h-13.5 flex-none items-center gap-3 rounded-2xl px-3', checked && 'bg-field']}>
    <input
      type="radio"
      class="size-5.5 flex-none appearance-none rounded-full border-[1.5px] border-outline checked:border-7 checked:border-blue checked:bg-white"
      {name}
      {checked}
      disabled={locked}
      onchange={chosen}
    />
    <span class="flex min-w-0 flex-1 flex-col">
      <span class="truncate font-medium first-letter:uppercase max-mid:text-16">{label}</span>
      {#if sub}<span class="truncate text-13 text-muted">{sub}</span>{/if}
    </span>
  </label>
{/snippet}
