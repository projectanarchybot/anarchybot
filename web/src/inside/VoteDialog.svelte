<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import type { ConversationView } from '../lib/conversation.svelte'
  import { t } from '../lib/page-texts'
  import { newId } from '../lib/route'
  import Alert from '../ui/Alert.svelte'
  import Dialog from '../ui/Dialog.svelte'
  import Field from '../ui/Field.svelte'
  import Segmented from '../ui/Segmented.svelte'
  import SwitchLine from '../ui/SwitchLine.svelte'

  /** A new vote of the person, in a group. */
  let { conversation, onclose }: { conversation: ConversationView; onclose: () => void } = $props()

  const app = useApp()
  const opening = new Asking()
  const HOUR_MS = 60 * 60 * 1000
  const LASTS = [
    { value: '1', label: t.vote.hour },
    { value: '24', label: t.vote.day },
    { value: '72', label: t.vote.days },
    { value: '168', label: t.vote.week },
  ]

  let question = $state('')
  let written = $state('')
  let several = $state(false)
  let secret = $state(false)
  let lasts = $state('24')
  let tried = $state(false)
  /** The same for every try, so that one that arrived twice is one vote. */
  const ids = { messageId: newId(), id: newId() }

  const options = $derived([...new Set(written.split('\n').map((line) => line.trim()).filter(Boolean))])
  const unasked = $derived(tried && question.trim() === '')
  const few = $derived(tried && (options.length < 2 || options.length > 10))

  async function open() {
    tried = true
    if (unasked || few) return
    const vote = { conversationId: conversation.id, ...ids, question: question.trim(), options, several, secret }
    const done = await opening.run(() => app.ask({ type: 'putVote', ...vote, endsAt: Date.now() + Number(lasts) * HOUR_MS }))
    if (done) onclose()
  }
</script>

<Dialog title={t.vote.title} submitLabel={t.vote.send} busy={opening.busy} {onclose} onsubmit={() => void open()}>
  <div class="flex flex-col gap-4">
    <Field label={t.vote.question} error={unasked ? t.vote.unasked : undefined}>
      {#snippet children(field)}
        <input class="control" {...field} maxlength="200" data-autofocus bind:value={question} />
      {/snippet}
    </Field>
    <Field label={t.vote.options} error={few ? t.vote.few : undefined}>
      {#snippet children(field)}
        <textarea class="control min-h-28 resize-y py-3.5 max-mid:text-16" {...field} bind:value={written}></textarea>
      {/snippet}
    </Field>
    <div>
      <SwitchLine name={t.vote.several} get={() => several} set={(on) => (several = on)} />
      <SwitchLine name={t.vote.secret} get={() => secret} set={(on) => (secret = on)} />
    </div>
    <div class="flex flex-col gap-2">
      <span class="font-medium" aria-hidden="true">{t.vote.lasts}</span>
      <Segmented label={t.vote.lasts} options={LASTS} bind:value={lasts} fill wraps />
    </div>
    {#if opening.failure}<Alert>{opening.failure}</Alert>{/if}
  </div>
</Dialog>
