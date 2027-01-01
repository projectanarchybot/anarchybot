<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { roughNow } from '../lib/clock.svelte'
  import type { ConversationView } from '../lib/conversation.svelte'
  import { day, daysBetween, list, timeOfDay } from '../lib/format'
  import { latest } from '../lib/latest.svelte'
  import { t } from '../lib/page-texts'
  import Alert from '../ui/Alert.svelte'

  /** A vote under a message, as whoever reads it sees it. A touch chooses, another takes it back. */
  let { conversation, voteId }: { conversation: ConversationView; voteId: string } = $props()

  const app = useApp()
  const casting = new Asking()
  const tally = latest(() => {
    void conversation.voted
    const question = { type: 'vote', conversationId: conversation.id, voteId } as const
    return () => app.ask(question)
  })

  const vote = $derived(tally.value)
  const total = $derived(vote?.choices.reduce((sum, choice) => sum + choice.votes, 0) ?? 0)
  const closed = $derived(vote !== undefined && (vote.closed || vote.endsAt <= roughNow()))

  /** Who is with the choice that leads, or that the vote names nobody. */
  const leading = $derived.by(() => {
    if (!vote) return ''
    if (vote.secret) return t.vote.hidden
    const first = vote.choices.reduce((best, choice) => (choice.votes > best.votes ? choice : best))
    const who = [...first.names, ...(first.mine ? [t.vote.you] : [])]
    return who.length > 0 ? t.vote.voters(list(who), first.text) : ''
  })
  const ends = $derived.by(() => {
    if (!vote) return ''
    if (closed) return t.vote.closed
    const time = timeOfDay(vote.endsAt)
    return daysBetween(vote.endsAt, roughNow()) === 0 ? t.vote.closesToday(time) : t.vote.closesOn(day.format(vote.endsAt), time)
  })

  function choose(at: number) {
    const mine = vote!.choices.flatMap((choice, index) => (choice.mine ? [index] : []))
    const others = mine.filter((index) => index !== at)
    const choices = mine.includes(at) ? others : vote!.several ? [...others, at] : [at]
    void casting.run(() => app.ask({ type: 'castVote', conversationId: conversation.id, voteId, choices }))
  }
</script>

{#if vote}
  <section class="flex w-full max-w-[420px] flex-col gap-2 rounded-[22px] bg-card p-4 text-left ring-1 ring-line ring-inset" aria-label={vote.question}>
    <h3 class="font-semibold [overflow-wrap:anywhere]">{vote.question}</h3>
    <ul class="flex flex-col gap-2">
      {#each vote.choices as choice, at (at)}
        <li>
          <button
            type="button"
            class={['relative flex min-h-12 w-full items-center gap-3 overflow-hidden rounded-2xl bg-field px-4 py-2 text-left', choice.mine && 'ring-2 ring-blue ring-inset']}
            aria-pressed={choice.mine}
            disabled={closed || !app.participates}
            onclick={() => choose(at)}
          >
            <span class="absolute inset-y-0 left-0 bg-blue-soft" style:width="{total ? (choice.votes / total) * 100 : 0}%" aria-hidden="true"></span>
            <span class="relative min-w-0 flex-1 font-medium [overflow-wrap:anywhere]">{choice.text}</span>
            <span class="relative flex-none text-13 text-muted tabular-nums">{t.vote.votes(choice.votes)}</span>
          </button>
        </li>
      {/each}
    </ul>
    <p class="text-13 text-muted">{leading} {ends}</p>
    {#if casting.failure}<Alert>{casting.failure}</Alert>{/if}
  </section>
{:else if tally.failure}
  <Alert>{tally.failure}</Alert>
{/if}
