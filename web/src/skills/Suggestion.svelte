<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { usd } from '../lib/format'
  import { latest } from '../lib/latest.svelte'
  import type { Skill, SkillProposal } from '../lib/protocol'
  import { newId, skillHref } from '../lib/route'
  import { t } from '../lib/page-texts'
  import Bot from '../ui/Bot.svelte'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Difference from '../ui/Difference.svelte'
  import { draftOf } from './drafts'
  import ProofDialog from './ProofDialog.svelte'
  import AgentToggles from '../ui/AgentToggles.svelte'

  /** `skill` is the one it changes, absent for a new one. */
  type Props = { proposal: SkillProposal; skill?: Skill }
  let { proposal, skill }: Props = $props()

  const app = useApp()
  const answering = new Asking()
  const agent = $derived(app.agent(proposal.agentId))

  /** Who uses a new one. Accepting is what gives it, so the person says to whom. */
  // svelte-ignore state_referenced_locally
  let chosen = $state([proposal.agentId])

  /** The line that says what it is for is shown with the text only when it changes too. */
  const whole = (about: string, text: string) => (skill && skill.about === proposal.about ? text : `${about}\n\n${text}`)

  /** Only a change of a skill with examples kept can be tried first. */
  const trial = latest(() => {
    void app.workspace?.skillsRev
    const id = proposal.id
    return skill && app.participates ? () => app.ask({ type: 'proofCost', proposalId: id }) : undefined
  })
  let proving = $state(false)

  async function accept() {
    const draft = draftOf(proposal, skill, agent.color, newId())
    if (!skill) draft.agentIds = chosen
    const done = await answering.run(() => app.ask({ type: 'putSkill', skill: draft, answers: proposal.id }))
    if (done && !skill) location.replace(skillHref(draft.id))
  }
</script>

<article class="flex flex-none flex-col gap-3 rounded-[22px] border border-blue p-4">
  <div class="flex items-center gap-3">
    <Bot {agent} />
    <div class="min-w-0">
      <h3 class="font-semibold">{skill ? t.skills.suggestsChange(agent.name) : t.skills.suggestsNew(agent.name)}</h3>
      <p class="text-13 text-muted [overflow-wrap:anywhere]">{proposal.reason}</p>
    </div>
  </div>
  {#if proposal.stale}<p class="text-13 text-orange-ink">{t.skills.stale}</p>{/if}
  <div class="max-h-80 overflow-y-auto">
    <Difference before={skill ? whole(skill.about, skill.text) : ''} after={whole(proposal.about, proposal.text)} label={t.skills.difference} />
  </div>
  {#if !skill}<AgentToggles label={t.skills.usedBy} bind:agentIds={chosen} />{/if}
  {#if answering.failure}<Alert>{answering.failure}</Alert>{/if}
  {#if trial.value && trial.value.examples > 0}
    {const cost = $derived(trial.value.costUsd)}
    <Button class="h-11 self-start px-4.5" onclick={() => (proving = true)}>{t.skills.prove}</Button>
    <p class="text-13 text-muted">{t.skills.proveNote(trial.value.examples, cost === undefined ? undefined : usd(Math.max(cost, 0.01)))}</p>
  {/if}
  {#if app.participates}
    <div class="flex items-center gap-2">
      <Button look="strong" class="h-10 px-4.5" aria-busy={answering.busy} onclick={() => void accept()}>{t.skills.accept}</Button>
      <Button onclick={() => (location.hash = skillHref(skill?.id ?? proposal.id, 'change'))}>{t.skills.change}</Button>
      <span class="flex-1"></span>
      <Button look="quiet" onclick={() => void answering.run(() => app.ask({ type: 'refuseSkillProposal', id: proposal.id }))}>{t.skills.refuse}</Button>
    </div>
  {/if}
</article>
{#if proving}
  <ProofDialog
    proposalId={proposal.id}
    onclose={() => (proving = false)}
    onuse={() => {
      proving = false
      void accept()
    }}
  />
{/if}
