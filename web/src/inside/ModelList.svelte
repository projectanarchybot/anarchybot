<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { comingAt } from '../lib/format'
  import { latest } from '../lib/latest.svelte'
  import { modelGroups } from '../lib/page-agents'
  import { t } from '../lib/page-texts'
  import type { Engine, ModelOfRoutine, Profile } from '../lib/protocol'
  import { why } from '../lib/refusal'
  import Alert from '../ui/Alert.svelte'
  import BrandMark from '../ui/BrandMark.svelte'
  import { markAt, markOf } from '../ui/brands'
  import Segmented from '../ui/Segmented.svelte'

  /**
   * Every model the bot may be given, written to its profile as soon as one is picked. With `own`,
   * it picks instead the model of something else the bot does, and writes nothing.
   */
  type Own = { model?: ModelOfRoutine; onpick: (model?: ModelOfRoutine) => void }
  let { agentId, conversationId, own }: { agentId: string; conversationId?: string; own?: Own } = $props()

  type Care = NonNullable<Profile['care']>
  type Choice = { engine: Engine; model: string; care: Care }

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
  const shown = $derived<Choice>(picked ?? { engine: agent.engine, model: agent.model, care: profile.value?.care ?? 'balanced' })
  const current = $derived(own ? own.model : shown)

  /** What stands in the way of the account in use of a program. */
  function standing(engine: Engine) {
    const account = app.settings?.accounts.find((one) => one.chosen && one.engine === engine)
    if (!account) return undefined
    if (!account.account) return { note: t.models.signedOut, left: true }
    return account.resetsAt === undefined ? undefined : { note: t.accounts.resets(comingAt(account.resetsAt, Date.now())), left: false }
  }

  // Only what is connected: an account that left stays in the list while the bot still answers with it.
  const groups = $derived(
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

  /** What a name says of its model. One that says nothing goes without the line. */
  function nature(label: string): string | undefined {
    if (/\b(opus|sol|pro)\b/i.test(label)) return t.inside.modelNature.best
    if (/\bsonnet\b/i.test(label)) return t.inside.modelNature.good
    if (/\b(haiku|luna|mini)\b/i.test(label)) return t.inside.modelNature.quick
    return undefined
  }

  async function choose(change: Partial<Choice>) {
    const choice = { ...shown, ...change }
    picked = choice
    failure = undefined
    try {
      await app.ask({ type: 'setModel', agentId, conversationId, ...choice })
    } catch (error) {
      failure = why(error)
    }
    // The server told how the bot stands before answering.
    if (picked === choice) picked = undefined
  }
</script>

<!-- Who may not change the bot sees how it stands; the server refuses them too. -->
<fieldset class="flex min-w-0 flex-col" disabled={!app.participates || (!own && (agent.useOnly || !profile.value))}>
  <div class="flex flex-col" role="radiogroup" aria-label={t.inside.modelOf(agent.name)}>
    {#if own}{@render choice(t.inside.sameAsBot, undefined, own.model === undefined, () => own.onpick())}{/if}
    {#each groups as group (group.name)}
      <h3 class="flex items-center gap-2 px-2.5 pt-3 pb-1 text-13 font-medium text-muted"><BrandMark src={group.mark} size={18} />{group.name}</h3>
      {#if group.note}<p class="px-2.5 pb-1 text-13 text-muted">{group.note}</p>{/if}
      {#each group.options as option (option.model)}
        {const picks = $derived({ engine: option.engine, model: option.model })}
        {@render choice(option.label, nature(option.label), option.engine === current?.engine && option.model === current.model, () =>
          own ? own.onpick(picks) : void choose(picks),
        )}
      {/each}
    {/each}
  </div>
  {#if !own}
    <h3 class="px-2.5 pt-3 pb-1.5 text-13 font-medium text-muted">{t.inside.thinking}</h3>
    <Segmented
      label={t.inside.thinking}
      options={(['fast', 'balanced', 'careful'] as const).map((value) => ({ value, label: t.inside.careNames[value] }))}
      bind:value={() => shown.care, (care) => void choose({ care })}
      fill
    />
    <p class="px-2.5 pt-2.5 pb-1.5 text-13 text-muted">{t.inside.modelHolds(agent.name)}</p>
    {#if profile.failure ?? failure}<Alert>{profile.failure ?? failure}</Alert>{/if}
  {/if}
</fieldset>

{#snippet choice(label: string, sub: string | undefined, checked: boolean, chosen: () => void)}
  <label class={['flex min-h-15 flex-none items-center gap-3 rounded-2xl px-3', checked && 'bg-field']}>
    <input
      type="radio"
      class="size-5.5 flex-none appearance-none rounded-full border-[1.5px] border-outline checked:border-7 checked:border-blue checked:bg-white"
      {name}
      {checked}
      onchange={chosen}
    />
    <span class="flex min-w-0 flex-1 flex-col">
      <span class="truncate font-medium first-letter:uppercase max-mid:text-16">{label}</span>
      {#if sub}<span class="truncate text-13 text-muted">{sub}</span>{/if}
    </span>
  </label>
{/snippet}
