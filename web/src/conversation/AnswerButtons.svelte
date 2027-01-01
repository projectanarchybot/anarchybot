<script module lang="ts">
  import { lazy } from '../lib/lazy'

  // Few requests are answered by writing.
  const requestForm = lazy(() => import('../sites/RequestForm.svelte'))
  const locationButtons = lazy(() => import('./LocationButtons.svelte'))
</script>

<script lang="ts">
  import type { Snippet } from 'svelte'
  import { narrow, useApp } from '../lib/app.svelte'
  import type { Answer, Approval } from '../lib/protocol'
  import { why } from '../lib/refusal'
  import { browserHref } from '../lib/route'
  import { choicesOf } from '../flows/path'
  import { t } from '../lib/page-texts'
  import ActionButton from '../ui/ActionButton.svelte'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import HoldButton from '../ui/HoldButton.svelte'
  import CodeShown from './CodeShown.svelte'
  import { yesOrNo } from './describe'

  type Props = {
    approval: Approval
    /** Where the browser to take over is. The open conversation, when not said. */
    conversationId?: string
    /** Refusing stands out where there are many requests. */
    refuseLook?: 'quiet' | 'danger'
    /** Something else to do with the request, beside the answers. */
    more?: Snippet
    /** On the first screen: the verbs of what is asked, and what else to do beside allowing it. */
    home?: { allow: string; refuse: string; other: Snippet }
    /** Only yes and no, side by side at any size, in the verbs of what is asked. */
    pair?: { allow: string; refuse: string }
    /** On the card of a conversation, where a proof is done now or its step is left aside. */
    card?: boolean
  }
  let { approval, conversationId, refuseLook = 'quiet', more, home, pair, card = false }: Props = $props()

  const app = useApp()
  const handover = $derived(approval.kind === 'handover')
  const proving = $derived(card && approval.proof === true)
  /** A flow asking before its next step: it goes on or stops, and takes a word along. */
  const step = $derived(approval.kind === 'step')
  /** The server says which yes takes a held button. */
  const held = $derived(approval.weight === 'hold' && !handover)
  /**
   * Nothing to allow for good: there is no identical request to come, each use that spends is asked,
   * or a lasting yes would let the next one go without the held button.
   */
  const once = $derived(!yesOrNo(approval) || approval.kind === 'adjust' || approval.kind === 'plan' || approval.kind === 'certificate' || approval.cost !== undefined || held)
  const allowing = $derived(pair?.allow ?? home?.allow ?? (step ? t.goOn : t.authorize))
  const refusing = $derived(pair?.refuse ?? home?.refuse ?? (step ? t.stopHere : t.refuse))
  let added = $state('')
  /** The ways a flow waits for the person to choose between, by what each says. */
  const choices = $derived.by(() => {
    const run = step && app.workspace?.runs?.find((one) => one.conversationId === (conversationId ?? app.currentId))
    return run ? choicesOf(run, approval.target) : []
  })

  let sent = $state<Answer | undefined>()
  let failure = $state<string | undefined>()
  /** What stands, as the server told, or else what was just sent. */
  const answer = $derived(approval.answer ?? sent)
  const allowed = $derived(approval.answer !== undefined && approval.answer !== 'refuse' && approval.answer !== 'expired')
  const phase = $derived(allowed ? 'done' : sent && sent !== 'refuse' ? 'busy' : 'idle')
  const other = $derived(allowed ? app.otherPerson(approval.by) : undefined)

  function reply(value: Answer, way?: number) {
    if (answer) return
    sent = value
    failure = undefined
    app.ask({ type: 'answer', approvalId: approval.id, answer: value, text: added.trim() || undefined, way }).catch((error: unknown) => {
      sent = undefined
      failure = why(error)
    })
  }
</script>

<!-- What only the person does is not authorized: they go and do it, and giving the browser back answers. -->
{#snippet authorize(size: string)}
  {#if handover && !approval.answer}
    <Button look="strong" class={size} onclick={() => (location.hash = browserHref(conversationId ?? app.currentId ?? ''))}>{proving ? t.browser.markNow : t.panelNames.browser}</Button>
  {:else if held}
    <HoldButton
      label={approval.cost !== undefined ? t.hold.pay : t.hold.authorize}
      working={approval.cost !== undefined ? t.hold.paying : t.hold.authorizing}
      busyLabel={t.sendingAnswer}
      doneLabel={other ? t.allowedBy(other) : t.answers.once}
      {phase}
      class={size}
      onheld={() => reply('once')}
    />
  {:else}
    <ActionButton label={allowing} busyLabel={t.sendingAnswer} doneLabel={other ? t.allowedBy(other) : step ? t.wentOn : t.answers.once} {phase} class={size} onclick={() => reply('once')} />
  {/if}
{/snippet}

{#snippet word()}
  {#if step && !approval.answer}
    <input class="control h-11 max-mid:text-16" aria-label={t.addForStep} placeholder={t.addForStep} autocomplete="off" bind:value={added} />
  {/if}
{/snippet}

<!-- Between once and always: it lasts until the request is done. -->
{#snippet forThis(look: 'quiet' | 'outline', size: string)}
  <Button {look} class={size} inert={answer !== undefined} onclick={() => reply('turn')}>{t.authorizeTurn}</Button>
{/snippet}

<!-- The server says which requests are asked every time: there "always" would promise nothing. -->
{#snippet always(look: 'quiet' | 'outline', size?: string)}
  {#if !approval.eachTime}
    <Button {look} class={size} inert={answer !== undefined} onclick={() => reply('always')}>{t.authorizeAlways}</Button>
  {/if}
{/snippet}

<!-- Reaches further than the other two, so it stands apart from them. -->
{#snippet forGood()}
  <div class="flex flex-wrap justify-center gap-1">
    {@render forThis('quiet', 'h-11')}
    {@render always('quiet', 'h-11')}
  </div>
{/snippet}

{#if failure}<Alert>{failure}</Alert>{/if}
{#if approval.answer === 'expired'}
  <p class="text-muted" role="status">{t.answers.expired}</p>
{:else if !app.participates}
  {@render more?.()}
{:else if approval.kind === 'location'}
  {#if !approval.answer}
    {#await locationButtons() then { default: LocationButtons }}
      <LocationButtons {approval} answered={answer !== undefined} onrefuse={() => reply('refuse')} />
    {/await}
  {/if}
  {@render more?.()}
{:else if approval.kind === 'signIn' || approval.kind === 'pay' || approval.kind === 'confirm'}
  {#await requestForm() then { default: RequestForm }}<RequestForm {approval} {conversationId} />{/await}
  {@render more?.()}
{:else if choices.length > 0 && !approval.answer}
  {@render word()}
  <div class="flex flex-col gap-2" role="group" aria-label={t.chooseWay}>
    {#each choices as choice (choice.to)}
      <Button class="min-h-11 px-4.5 py-2" inert={answer !== undefined} onclick={() => reply('once', choice.to)}>{choice.if}</Button>
    {/each}
  </div>
  <Button look="quiet" class="h-10" data-safe inert={answer !== undefined} onclick={() => reply('refuse')}>{refusing}</Button>
  {@render more?.()}
{:else if proving}
  <div class="flex gap-2">
    {@render authorize('h-12 flex-1 [--half:24px] mid:h-11 mid:[--half:22px]')}
    <Button look="outline" class="h-12 flex-1 mid:h-11" inert={answer !== undefined} onclick={() => reply('refuse')}>{t.browser.setAside}</Button>
  </div>
{:else if home}
  {@render word()}
  <div class="flex gap-2">
    {#if narrow.current}{@render home.other()}{/if}
    {@render authorize('h-11 flex-1 max-mid:h-12 [--half:22px]')}
    {#if !narrow.current}{@render home.other()}{/if}
  </div>
  {#if app.advanced && !once}{@render forGood()}{/if}
  <!-- A phone reads before it refuses: the answer is in the conversation. -->
  {#if !narrow.current}
    <Button look="quiet" class="h-10" data-safe inert={answer !== undefined} onclick={() => reply('refuse')}>{refusing}</Button>
  {/if}
{:else if narrow.current || pair || held}
  {@render word()}
  <div class="flex gap-2">
    <Button look={refuseLook === 'danger' ? 'danger' : 'outline'} class={['h-12 mid:h-11', held ? 'px-4' : 'flex-1']} inert={answer !== undefined} onclick={() => reply('refuse')}>
      {refusing}
    </Button>
    {@render authorize('h-12 flex-1 [--half:24px] mid:h-11 mid:[--half:22px]')}
  </div>
  {#if !once && !pair}{@render forGood()}{/if}
  {@render more?.()}
{:else}
  {@render word()}
  <div class="flex flex-wrap items-center gap-2">
    {@render authorize('h-10 px-4.5')}
    {#if !once}
      {@render forThis('outline', '')}
      {@render always('outline')}
    {/if}
    {@render more?.()}
    <span class="flex-1"></span>
    <Button look={refuseLook} inert={answer !== undefined} onclick={() => reply('refuse')}>{refusing}</Button>
  </div>
{/if}
{#if approval.coded && !answer && app.participates}<CodeShown approvalId={approval.id} />{/if}
