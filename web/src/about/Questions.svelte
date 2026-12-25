<script lang="ts">
  import { SvelteSet } from 'svelte/reactivity'
  import { narrow, useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { latest } from '../lib/latest.svelte'
  import { dayOf } from '../lib/page-format'
  import { t } from '../lib/page-texts'
  import type { Finding, FindingSide, MemoryQuestion } from '../lib/protocol'
  import ProposalCard from '../memory/ProposalCard.svelte'
  import Alert from '../ui/Alert.svelte'
  import Bot from '../ui/Bot.svelte'
  import Button from '../ui/Button.svelte'
  import FindingCard from '../ui/FindingCard.svelte'
  import SwitchLine from '../ui/SwitchLine.svelte'
  import { originOf } from './origin'

  /** Another one when what waits for an answer may have changed. */
  let { revision }: { revision: string } = $props()

  const app = useApp()
  const answering = new Asking()
  const now = Date.now()

  const memory = latest(() => {
    void revision
    return () => app.ask({ type: 'memory' })
  })
  const findings = latest(() => {
    void revision
    return () => app.ask({ type: 'memoryFindings' })
  })
  const proposals = $derived(memory.value?.proposals ?? [])
  /** A sentence about the person. What was brought from elsewhere is reviewed in its own dialog. */
  const notes = $derived(proposals.filter((one) => one.title === undefined && one.origin !== 'imported'))
  const pages = $derived(proposals.filter((one) => one.title !== undefined))
  /** The ones to be told only to the bot that proposed them. */
  const onlyOne = new SvelteSet<string>()

  const answer = (question: MemoryQuestion) => void answering.inTurn(question, () => app.ask(question))
  const decide = (id: string, verdict: 'join' | 'one' | 'other' | 'neither') => void answering.inTurn(id, () => app.ask({ type: 'answerFinding', id, verdict }))

  /** Both are sentences kept, so that one of them may be chosen or the two become one. */
  const kept = ({ one, other }: Finding): boolean => one.noteId !== undefined && other.noteId !== undefined

  const lines = (finding: Finding) =>
    [finding.one, finding.other].map((side, at) => ({ key: at === 0 ? 'one' : 'other', text: side.text, note: from(side) }))

  function from({ noteId, agentId = '', origin, at }: FindingSide): string | undefined {
    if (noteId === undefined) return t.about.rules(app.agent(agentId).name)
    return origin && at !== undefined ? originOf({ origin, at, agentId }, app, now) : undefined
  }
</script>

{#if memory.failure ?? findings.failure ?? answering.failure}<Alert>{memory.failure ?? findings.failure ?? answering.failure}</Alert>{/if}

{#each notes as proposal (proposal.id)}
  {const agent = $derived(app.agent(proposal.agentId))}
  <article class={['aside-card', narrow.current && 'border-[1.5px] border-orange!']}>
    <div class="flex items-center gap-3">
      <Bot {agent} size={44} state="waiting" />
      <div class="min-w-0 flex-1">
        <h2 class="text-16 font-semibold leading-5.5">{t.about.mayRemember}</h2>
        {#if narrow.current}
          <p class="leading-5 [overflow-wrap:anywhere]">{proposal.text}</p>
        {:else}
          <p class="text-13 text-muted">{t.about.fromConversationOf(dayOf(proposal.at, now))}</p>
        {/if}
      </div>
    </div>
    {#if !narrow.current}
      <p class="text-15 leading-5.5 [overflow-wrap:anywhere]">{proposal.text}</p>
      <SwitchLine name={t.about.everyBot} get={() => !onlyOne.has(proposal.id)} set={(on) => (on ? onlyOne.delete(proposal.id) : onlyOne.add(proposal.id))} />
    {/if}
    <div class="flex gap-2">
      <Button class="h-11 flex-1 max-mid:h-12" onclick={() => answer({ type: 'answerProposal', id: proposal.id, keep: false })}>{t.about.no}</Button>
      <Button look="strong" class="h-11 flex-1 max-mid:h-12" onclick={() => answer({ type: 'answerProposal', id: proposal.id, keep: true, everyone: !onlyOne.has(proposal.id) })}>
        {t.about.yes}
      </Button>
    </div>
  </article>
{/each}

{#each pages as proposal (proposal.id)}
  <ProposalCard {proposal} />
{/each}

{#each findings.value?.list ?? [] as finding (finding.id)}
  {#if finding.kind === 'clash'}
    <FindingCard
      icon="waypoints"
      tone="orange"
      title={t.about.which}
      lines={lines(finding)}
      choose={{ run: (verdict) => decide(finding.id, verdict === 'one' ? 'one' : 'other'), disabled: !kept(finding) }}
    >
      <Button look="quiet" class="h-11 self-end px-3" onclick={() => decide(finding.id, 'neither')}>{t.about.both}</Button>
    </FindingCard>
  {:else}
    <FindingCard
      icon="layoutGrid"
      tone="blue"
      title={t.about.joinThese}
      lines={lines(finding)}
      keep={{ label: t.about.leave, run: () => decide(finding.id, 'neither') }}
      act={kept(finding) ? { label: t.about.join, run: () => decide(finding.id, 'join') } : undefined}
    />
  {/if}
{/each}
