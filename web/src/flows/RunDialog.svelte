<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { conversationHref, newId } from '../lib/route'
  import { t } from '../lib/page-texts'
  import Alert from '../ui/Alert.svelte'
  import Dialog from '../ui/Dialog.svelte'

  type Props = { flowId: string; onclose: () => void }
  let { flowId, onclose }: Props = $props()

  const app = useApp()
  const starting = new Asking()
  let request = $state('')

  async function start() {
    const text = request.trim()
    if (text === '') return
    const conversationId = newId()
    const question = { type: 'runFlow', id: flowId, conversationId, message: { id: newId(), text } } as const
    if (await starting.run(() => app.ask(question))) location.hash = conversationHref(conversationId)
  }
</script>

<Dialog title={t.flows.runNow} submitLabel={t.flows.start} busy={starting.busy} {onclose} onsubmit={() => void start()}>
  <div class="flex flex-col gap-3">
    {#if starting.failure}<Alert>{starting.failure}</Alert>{/if}
    <label class="flex flex-col gap-2 font-medium">
      {t.flows.ask}
      <textarea class="control min-h-29 resize-none py-3 font-normal max-mid:text-16" data-autofocus required bind:value={request}></textarea>
    </label>
  </div>
</Dialog>
