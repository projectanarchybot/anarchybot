<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { t } from '../lib/page-texts'
  import Alert from '../ui/Alert.svelte'
  import Dialog from '../ui/Dialog.svelte'
  import { Proof } from './proof.svelte'
  import ProofNote from './ProofNote.svelte'
  import type { Proven } from './returning'

  /** Away from the computer, `command` waits for a yes of the person. */
  type Props = { title: string; command: Proven; onclose: () => void }
  let { title, command, onclose }: Props = $props()

  const asking = new Asking()
  const proof = new Proof(useApp())

  function confirm() {
    if (proof.byAccount) void asking.run(() => proof.go(command))
  }
</script>

<Dialog {title} submitLabel={proof.byAccount ? t.places.prove : undefined} busy={asking.busy || proof.offline} {onclose} onsubmit={confirm}>
  <div class="flex flex-col gap-3">
    <ProofNote {proof} />
    {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
  </div>
</Dialog>
