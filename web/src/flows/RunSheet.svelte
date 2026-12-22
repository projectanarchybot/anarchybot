<script lang="ts">
  import type { FlowRun } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import IconButton from '../ui/IconButton.svelte'
  import Modal from '../ui/Modal.svelte'
  import RunCard from './RunCard.svelte'

  type Props = { run: FlowRun; onclose: () => void }
  let { run, onclose }: Props = $props()

  const titleId = $props.id()
</script>

<!-- The card of the flow where there is no room beside the conversation. -->
<Modal labelledby={titleId} width={400} {onclose}>
  <div class="flex min-h-0 flex-col gap-3 overflow-y-auto p-4">
    <header class="flex items-center justify-between">
      <h2 class="text-18 font-semibold" id={titleId}>{t.flows.title}</h2>
      <IconButton icon="x" label={t.close} look="outline" size={44} onclick={onclose} />
    </header>
    <RunCard {run} />
  </div>
</Modal>
