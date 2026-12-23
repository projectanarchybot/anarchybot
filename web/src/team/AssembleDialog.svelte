<script lang="ts">
  import ModelChoice from '../agents/ModelChoice.svelte'
  import { useApp } from '../lib/app.svelte'
  import { choosable } from '../lib/agents'
  import { nameProblem, type NameProblem } from '../lib/page-agents'
  import { Asking } from '../lib/asking.svelte'
  import type { Engine, Profile, Workspace } from '../lib/protocol'
  import { newId } from '../lib/route'
  import { t } from '../lib/page-texts'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Dialog from '../ui/Dialog.svelte'
  import Field from '../ui/Field.svelte'
  import Spinner from '../ui/Spinner.svelte'
  import ProposalCard from './ProposalCard.svelte'

  type Props = { workspace: Workspace }
  let { workspace }: Props = $props()

  const app = useApp()
  const asking = new Asking()

  /** The coordinator starts on what the latest agent runs on, or else on the program with an account. */
  function start(): { engine: Engine; model: string } {
    const latest = choosable(workspace.agents).at(-1)
    if (latest) return { engine: latest.engine, model: latest.model }
    const engine = app.settings?.engines.find((one) => one.account)?.engine ?? 'claude'
    return { engine, model: workspace.models[engine][0] ?? '' }
  }

  let goal = $state('')
  let engine = $state(start().engine)
  let model = $state(start().model)
  let proposals = $state<{ id: string; profile: Profile; problem?: NameProblem }[]>([])

  async function propose() {
    if (goal.trim() === '') return
    await asking.run(async () => {
      const found = await app.ask({ type: 'assemble', goal: goal.trim(), engine, model })
      proposals = found.map((profile) => ({ id: newId(), profile }))
    })
  }

  function check() {
    proposals.forEach((one, index) => {
      one.profile.name = one.profile.name.trim()
      const before = proposals.slice(0, index).map((other) => ({ id: other.id, name: other.profile.name }))
      one.problem = nameProblem(one.profile.name, [...workspace.agents, ...before], one.id)
    })
    return proposals.every((one) => one.problem === undefined)
  }

  async function create() {
    if (!check()) return
    await asking.run(async () => {
      // Each one that was created leaves the list, so that trying again only creates what is left.
      for (let next = proposals[0]; next; next = proposals[0]) {
        await app.ask({ type: 'createAgent', agentId: next.id, profile: $state.snapshot(next.profile) })
        proposals.shift()
      }
      app.assembling = false
    })
  }

  function stop() {
    // A refusal is already logged by the connection.
    app.ask({ type: 'stopAssembly' }).catch(() => {})
  }

  function close() {
    if (asking.busy && proposals.length === 0) stop()
    app.assembling = false
  }
</script>

<Dialog
  title={t.team.assemble}
  submitLabel={proposals.length === 0 ? t.team.propose : t.team.create(proposals.length)}
  busy={asking.busy}
  onclose={close}
  onsubmit={() => void (proposals.length === 0 ? propose() : create())}
>
  <div class="flex flex-col gap-3.5">
    {#if proposals.length === 0}
      <Field label={t.team.goal}>
        {#snippet children(field)}
          <textarea class="control min-h-28 resize-none py-3 max-mid:text-16" placeholder={t.team.goalPlaceholder} {...field} bind:value={goal}></textarea>
        {/snippet}
      </Field>
      <ModelChoice {workspace} bind:engine bind:model />
    {/if}
    <p class="text-13 text-muted">{t.team.nothingYet}</p>
    {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
    <div class="flex items-center gap-3 empty:hidden" role="status">
      {#if asking.busy && proposals.length === 0}
        <Spinner label={t.team.proposing} />
        <span class="flex-1">{t.team.proposing}</span>
        <Button onclick={stop}>{t.team.stop}</Button>
      {/if}
    </div>
    {#if proposals.length > 0}
      <ul class="flex flex-col gap-3.5">
        {#each proposals as one, index (one.id)}
          <ProposalCard bind:profile={one.profile} problem={one.problem} onremove={() => proposals.splice(index, 1)} />
        {/each}
      </ul>
      <Button look="quiet" class="h-10 self-start px-2" onclick={() => (proposals = [])}>{t.team.again}</Button>
    {/if}
  </div>
</Dialog>
