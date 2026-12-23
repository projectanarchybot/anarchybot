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
  import IconTile from '../ui/IconTile.svelte'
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

  const row = 'flex min-h-15 w-full items-center gap-3 rounded-[18px] bg-field px-3.5 text-left'

  const answer = (question: MemoryQuestion) => void answering.run(() => app.ask(question))
  const decide = (id: string, verdict: 'join' | 'one' | 'other' | 'neither') => void answering.run(() => app.ask({ type: 'answerFinding', id, verdict }))

  /** Both are sentences kept, so that one of them may be chosen or the two become one. */
  const kept = ({ one, other }: Finding): boolean => one.noteId !== undefined && other.noteId !== undefined

  const eitherOf = ({ one, other }: Finding) => [
    { side: one, verdict: 'one' as const },
    { side: other, verdict: 'other' as const },
  ]

  function from({ noteId, agentId = '', origin, at }: FindingSide): string | undefined {
    if (noteId === undefined) return t.about.rules(app.agent(agentId).name)
    return origin && at !== undefined ? originOf({ origin, at, agentId }, app, now) : undefined
  }
</script>

{#snippet said(side: FindingSide)}
  <span class="flex min-w-0 flex-1 flex-col py-2">
    <span class="font-semibold [overflow-wrap:anywhere]">{side.text}</span>
    {#if from(side) !== undefined}<span class="text-13 text-muted">{from(side)}</span>{/if}
  </span>
{/snippet}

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
  <article class="aside-card">
    <div class="flex items-center gap-3">
      <IconTile icon={finding.kind === 'clash' ? 'waypoints' : 'layoutGrid'} tone={finding.kind === 'clash' ? 'orange' : 'blue'} />
      <h2 class="min-w-0 flex-1 text-16 font-semibold">{finding.kind === 'clash' ? t.about.which : t.about.joinThese}</h2>
    </div>
    {#if finding.kind === 'clash'}
      {#each eitherOf(finding) as { side, verdict } (verdict)}
        <button type="button" class={row} disabled={!kept(finding)} onclick={() => decide(finding.id, verdict)}>
          <span class="size-4.5 flex-none rounded-full border-2 border-muted" aria-hidden="true"></span>
          {@render said(side)}
        </button>
      {/each}
      <Button look="quiet" class="h-11 self-end px-3" onclick={() => decide(finding.id, 'neither')}>{t.about.both}</Button>
    {:else}
      <ul class="flex flex-col gap-3">
        {#each [finding.one, finding.other] as side (side)}
          <li class={row}>
            <span class="size-1 flex-none rounded-full bg-muted" aria-hidden="true"></span>
            {@render said(side)}
          </li>
        {/each}
      </ul>
      <div class="flex gap-2">
        <Button class="h-11 flex-1" onclick={() => decide(finding.id, 'neither')}>{t.about.leave}</Button>
        {#if kept(finding)}<Button look="strong" class="h-11 flex-1" onclick={() => decide(finding.id, 'join')}>{t.about.join}</Button>{/if}
      </div>
    {/if}
  </article>
{/each}
