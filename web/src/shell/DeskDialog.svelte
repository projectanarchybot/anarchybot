<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { t } from '../lib/page-texts'
  import Confirm from '../ui/Confirm.svelte'
  import Dialog from '../ui/Dialog.svelte'

  /** What the icon by the clock and the window of the program say over the page. */
  let { of }: { of: 'phone' | 'stop' | 'window' } = $props()

  const app = useApp()
  const asking = new Asking()
  const words = $derived(t.desk)

  /** Back to the page alone. */
  function close() {
    location.hash = ''
  }

  async function stop() {
    if (await asking.run(() => app.ask({ type: 'shutDown' }))) close()
  }
</script>

{#if of === 'stop'}
  <!-- Why it did not stop takes the place of what it would have cost. -->
  <Confirm icon="x" title={words.stop} text={asking.failure ?? words.stopText} confirmLabel={words.stopNow} onconfirm={() => void stop()} oncancel={close} />
{:else}
  <Dialog title={of === 'phone' ? words.phone : words.closing} cancelLabel={words.understood} width={400} onclose={close} onsubmit={close}>
    <p class="text-muted">{of === 'phone' ? words.phoneText : words.closingText}</p>
  </Dialog>
{/if}
