<script module lang="ts">
  import { lazy } from '../lib/lazy'

  // Only under an answer that has them.
  const proofBox = lazy(() => import('./Proof.svelte'))
  const splitRows = lazy(() => import('./Rows.svelte'))
</script>

<script lang="ts">
  import { untrack } from 'svelte'
  import { touch, useApp } from '../lib/app.svelte'
  import type { ConversationView, MessageView } from '../lib/conversation.svelte'
  import { keepReady, readyOf } from '../lib/kept'
  import { t } from '../lib/page-texts'
  import type { MailAccount } from '../lib/protocol'
  import { why } from '../lib/refusal'
  import { mailHref } from '../lib/route'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import CheckRow from '../ui/CheckRow.svelte'
  import CopyButton from '../ui/CopyButton.svelte'
  import Icon from '../ui/Icon.svelte'
  import TextDialog from '../ui/TextDialog.svelte'
  import PagePicture from './PagePicture.svelte'
  import PaidCard from './PaidCard.svelte'
  import VoteCard from './VoteCard.svelte'

  /**
   * What a bot put under its answer: a proposal, next steps to tick, a text ready to be sent
   * somewhere, a vote, how a page ended, what it paid alone, what shows it did what it says, or the
   * rows of a split request. A person's message has only a vote. `row`: the message on screen.
   */
  type Props = { conversation: ConversationView; message: MessageView; row: HTMLElement }
  let { conversation, message, row }: Props = $props()

  const app = useApp()
  const card = $derived(message.card!)
  const writes = $derived(app.participates || app.guest)
  /** It waits while it is the last its bot said and the person has said nothing after. */
  const waits = $derived(
    !conversation.messages
      .slice(conversation.messages.indexOf(message) + 1)
      .some((one) => one.agentId === undefined || one.agentId === message.agentId),
  )

  const field = () => row.closest('main')?.querySelector('textarea')

  function answer(text: string) {
    app.send(conversation, text)
    // On a touch screen, moving on to the text would open the keyboard.
    if (!touch.current) field()?.focus()
  }

  let ticked = $state<boolean[]>([])
  const chosen = $derived((card.steps ?? []).filter((_, at) => ticked[at]))

  /** As the person changed it, to be copied or sent. */
  let changed = $state(untrack(() => readyOf(message.id, app.person)))
  const text = $derived(changed ?? card.ready?.text ?? '')
  let changing = $state(false)
  let account = $state.raw<MailAccount>()
  let failure = $state<string>()

  $effect(() => {
    if (!card.ready || !app.participates) return
    // Without an account, the text is still there to be copied.
    untrack(() => app.ask({ type: 'mailAccounts' })).then((accounts) => (account = accounts[0]), () => {})
  })

  async function mail(subject: string) {
    failure = undefined
    try {
      const draft = await app.ask({ type: 'putMailDraft', draft: { account: account!.id, subject, text } })
      location.hash = mailHref(draft.id)
    } catch (error) {
      failure = why(error)
    }
  }
</script>

{#if card.once}
  <p class="text-13 text-muted">{t.once.answered}</p>
{/if}

{#if card.split}
  {#await splitRows() then { default: Rows }}<Rows {conversation} {message} />{/await}
{/if}

{#if card.proof}
  {#await proofBox() then { default: Proof }}<Proof {conversation} {message} />{/await}
{/if}

<!-- A guest answers nothing but in words, which the message already says. -->
{#if card.vote && !app.guest}
  <VoteCard {conversation} voteId={card.vote} />
{/if}

{#if card.page === app.person}
  <PagePicture conversationId={conversation.id} messageId={message.id} />
{/if}

{#each card.paid ?? [] as receipt, at (at)}
  <PaidCard conversationId={conversation.id} {receipt} />
{/each}

{#if card.proposal && writes && waits}
  <div class="flex flex-wrap gap-2">
    <Button look="strong" class="h-10 px-4.5 max-mid:h-11" onclick={() => answer(t.card.go)}>{t.card.go}</Button>
    <Button class="h-10 px-4.5 max-mid:h-11" onclick={() => field()?.focus()}>{t.card.other}</Button>
  </div>
{/if}

{#if card.steps}
  {#if writes && waits}
    <div class="flex flex-col gap-1" role="group" aria-label={t.card.steps}>
      {#each card.steps as step, at (at)}
        <CheckRow name={step} bind:checked={() => ticked[at] ?? false, (value) => (ticked[at] = value)} />
      {/each}
      <Button
        look="strong"
        class="mt-1.5 h-10 self-start px-4.5 max-mid:h-11"
        onclick={chosen.length > 0 ? () => answer(t.card.chosen(chosen)) : undefined}
      >
        {t.card.doSteps(chosen.length || card.steps.length)}
      </Button>
    </div>
  {:else}
    <ul class="list-disc pl-5" aria-label={t.card.steps}>
      {#each card.steps as step, at (at)}
        <li class="[overflow-wrap:anywhere]">{step}</li>
      {/each}
    </ul>
  {/if}
{/if}

{#if card.ready}
  {const ready = $derived(card.ready!)}
  <section class="flex flex-col gap-3 rounded-[22px] bg-card p-4 ring-1 ring-line ring-inset" aria-label={ready.title}>
    <header class="flex items-center gap-3">
      <Icon name="mail" color="blue" size={32} />
      <h3 class="min-w-0 flex-1 font-semibold [overflow-wrap:anywhere]">{ready.title}</h3>
      <CopyButton {text} size={44} />
    </header>
    <p class="leading-[23px] whitespace-pre-wrap [overflow-wrap:anywhere]">{text}</p>
    {#if failure}<Alert>{failure}</Alert>{/if}
    <div class="flex flex-wrap gap-2">
      {#if account}
        <Button look="strong" class="h-10 px-4.5 max-mid:h-11" onclick={() => void mail(ready.title)}>{t.card.byMail}</Button>
      {/if}
      <Button class="h-10 px-4.5 max-mid:h-11" onclick={() => (changing = true)}>{t.card.change}</Button>
    </div>
  </section>
{/if}

{#if changing}
  <TextDialog
    title={t.card.changing}
    label={t.card.field}
    {text}
    onclose={() => (changing = false)}
    onsave={(written) => {
      changed = written
      keepReady(conversation.id, message.id, app.person, written)
      changing = false
    }}
  />
{/if}
