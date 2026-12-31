<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { t } from '../lib/page-texts'
  import type { SiteLine } from '../lib/protocol'
  import Alert from '../ui/Alert.svelte'
  import Dialog from '../ui/Dialog.svelte'
  import MessageField from '../ui/MessageField.svelte'
  import Spinner from '../ui/Spinner.svelte'

  /** The talk of one visitor, where the person answers it. */
  type Props = { agentId: string; visit: string; title: string; onclose: () => void }
  let { agentId, visit, title, onclose }: Props = $props()

  const app = useApp()
  const asking = new Asking()
  const words = $derived(t.ties.site)

  let talk = $state.raw<SiteLine[]>()
  let text = $state('')

  void asking.run(async () => (talk = await app.ask({ type: 'siteVisit', agentId, visit })))

  async function send() {
    const given = text.trim()
    if (given === '') return
    if (await asking.run(async () => (talk = await app.ask({ type: 'answerVisitor', agentId, visit, text: given })))) text = ''
  }
</script>

<Dialog {title} submitLabel={words.send} cancelLabel={t.close} busy={asking.busy} {onclose} onsubmit={() => void send()}>
  <div class="flex flex-col gap-3.5">
    {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
    {#if talk}
      <ul class="flex flex-col gap-3.5" aria-live="polite">
        {#each talk as line, at (at)}
          <li class={['flex flex-col', line.who === 'visitor' ? 'items-start' : 'items-end']}>
            <span class="text-12 text-muted">{words.who[line.who]}</span>
            <p class={['max-w-[85%] whitespace-pre-wrap [overflow-wrap:anywhere]', line.who === 'person' && 'rounded-[22px] rounded-br-md bg-field px-4 py-2.5']}>{line.text}</p>
          </li>
        {/each}
      </ul>
    {:else if asking.busy}
      <div class="flex justify-center text-muted"><Spinner label={t.settingsPage.loading} /></div>
    {/if}
    <MessageField class="control max-h-40 min-h-12 py-3 max-mid:text-16" aria-label={words.write} placeholder={words.write} maxlength={1000} bind:value={text} onsend={() => void send()} />
  </div>
</Dialog>
