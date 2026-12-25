<script lang="ts">
  import CorrectDialog from '../about/CorrectDialog.svelte'
  import { originOf, SUBJECTS, UNDO_STAYS_MS } from '../about/origin'
  import { useApp } from '../lib/app.svelte'
  import { longDay } from '../lib/page-format'
  import { t } from '../lib/page-texts'
  import type { AnswerSource, Fact, KnownQuestion, MemoryQuestion } from '../lib/protocol'
  import { why } from '../lib/refusal'
  import { pageHref } from '../lib/route'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Icon from '../ui/Icon.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import RowMenu from '../ui/RowMenu.svelte'

  type Props = {
    /** The notes and pages that went with the message, as the one looking may see them now. */
    memories: AnswerSource[]
    /** Something was done to one of them. */
    onchange: () => void
  }
  let { memories, onchange }: Props = $props()

  const app = useApp()
  const now = Date.now()

  let opened = $state(false)
  let correcting = $state.raw<Fact>()
  let failure = $state<string>()
  /** What was just forgotten, while it can be brought back from here. */
  let gone = $state<string>()
  let going: ReturnType<typeof setTimeout>
  const say = (error: unknown) => (failure = why(error))

  function act(question: KnownQuestion | Extract<MemoryQuestion, { type: 'removeMemoryNote' }>, done: () => void) {
    failure = undefined
    app.ask(question).then(done, say)
  }

  function forget(id: string) {
    act({ type: 'removeMemoryNote', id }, () => {
      gone = id
      clearTimeout(going)
      going = setTimeout(() => {
        gone = undefined
        onchange()
      }, UNDO_STAYS_MS)
    })
  }

  function bringBack(id: string) {
    clearTimeout(going)
    act({ type: 'restoreFact', id }, () => {
      gone = undefined
      onchange()
    })
  }

  function subOf({ fact }: AnswerSource): string {
    if (!fact) return t.sources.kinds.page
    if (!fact.confirmed) return t.sources.supposed(app.agent(fact.agentId).name)
    return fact.origin === 'told' && !fact.former && !fact.sourceTaken ? t.sources.youSaid(longDay(fact.at)) : originOf(fact, app, now, true)
  }

  function menuOf({ id, fact }: AnswerSource) {
    if (!fact) return [{ name: t.sources.open, icon: 'bookOpen' as const, chosen: () => (location.hash = pageHref(id)) }]
    return [
      ...(fact.confirmed ? [] : [{ name: t.sources.right, icon: 'check' as const, chosen: () => act({ type: 'confirmFact', id }, onchange) }]),
      { name: t.about.correct, icon: 'pencil' as const, chosen: () => (correcting = fact) },
      { name: t.about.forget, icon: 'trash' as const, danger: true, chosen: () => forget(id) },
    ]
  }

  $effect(() => () => clearTimeout(going))
</script>

<!-- What of the memory went with the message, in a thin line that opens to each thing. -->
<button
  type="button"
  class={['flex h-9 items-center gap-1.5 self-start rounded-xl px-2.5 text-13 font-medium text-muted hover:bg-field', opened && 'bg-field']}
  aria-expanded={opened}
  onclick={() => (opened = !opened)}
>
  <Icon name="bookHeart" size={15} />{t.sources.remembered(memories.length)}<Icon name="chevronDown" size={14} class={opened ? 'rotate-180' : undefined} />
</button>
{#if failure}<Alert>{failure}</Alert>{/if}
{#if opened}
  <ul class="flex max-w-105 flex-col gap-2 rounded-3xl border border-line bg-card p-3">
    {#each memories as memory (`${memory.kind} ${memory.id}`)}
      {const look = $derived(memory.fact ? SUBJECTS[memory.fact.subject] : { icon: 'bookOpen' as const, tone: 'violet' as const })}
      <li class="flex items-start gap-3 rounded-[18px] bg-field px-3.5 py-3">
        {#if gone === memory.id}
          <p class="flex-1 self-center text-muted" role="status">{t.about.forgot}</p>
          <Button look="quiet" class="h-10 px-2" onclick={() => bringBack(memory.id)}>{t.things.undo}</Button>
        {:else}
          <IconTile icon={look.icon} tone={look.tone} size={28} />
          <span class="flex min-w-0 flex-1 flex-col gap-0.5">
            <span class="font-medium [overflow-wrap:anywhere]">{memory.fact?.text ?? memory.title}</span>
            <span class="text-13 text-muted">{subOf(memory)}</span>
          </span>
          {#if !memory.fact || app.participates}<RowMenu label={t.about.more(memory.fact?.text ?? memory.title)} look="muted" items={menuOf(memory)} />{/if}
        {/if}
      </li>
    {/each}
  </ul>
{/if}
{#if correcting}
  <CorrectDialog
    fact={correcting}
    brief
    onclose={() => {
      correcting = undefined
      onchange()
    }}
  />
{/if}
