<script lang="ts">
  import { touch, useApp } from '../lib/app.svelte'
  import type { ConversationView } from '../lib/conversation.svelte'
  import type { Unsent } from '../lib/kept'
  import { loadKept } from '../lib/loadKept'
  import { t } from '../lib/page-texts'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import { SAID, SAID_PLAIN } from './MessageRow.svelte'

  /** `onleave` moves the focus to the field, as the button that had it is gone. */
  let { conversation, onleave }: { conversation: ConversationView; onleave: () => void } = $props()

  const app = useApp()
  const tall = 'h-10 px-4.5 pointer-coarse:h-11'

  /** It goes with the id it had, so that trying twice never sends two. */
  function retry({ message }: Unsent) {
    app.send(conversation, message.text, undefined, message.id, message)
    // On a touch screen, moving on to the text would open the keyboard.
    if (!touch.current) onleave()
  }

  const forget = (id: string) => void loadKept().then((kept) => kept.forgetSent(id))

  /** Back to the field, after what is already there. */
  function change({ message: { id, text, quotes = [], uses = [] } }: Unsent) {
    conversation.unfail(id)
    conversation.draft = conversation.draft === '' ? text : `${conversation.draft}\n${text}`
    conversation.quoting = [...conversation.quoting, ...quotes]
    conversation.using = [...conversation.using, ...uses.filter((one) => !conversation.using.some((other) => other.kind === one.kind && other.id === one.id))]
    forget(id)
    onleave()
  }

  function takeOut({ message }: Unsent) {
    conversation.unfail(message.id)
    forget(message.id)
    if (!touch.current) onleave()
  }
</script>

{#each conversation.failed as one (one.message.id)}
  <div class="flex flex-col items-end gap-1.5" role="group" aria-label={t.unsent.said('')}>
    <p class={[SAID, SAID_PLAIN, 'whitespace-pre-wrap']}>{one.message.text}</p>
    <Alert class="text-13">{t.unsent.said(one.reason ? t.refusal[one.reason] : '')}</Alert>
    <div class="flex flex-wrap justify-end gap-2">
      <Button class={tall} onclick={() => retry(one)}>{t.pill.retry}</Button>
      <Button class={tall} onclick={() => change(one)}>{t.unsent.change}</Button>
      <Button class={tall} onclick={() => takeOut(one)}>{t.unsent.takeOut}</Button>
    </div>
  </div>
{/each}
