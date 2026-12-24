<script lang="ts">
  import type { ComponentProps } from 'svelte'
  import { t } from '../lib/page-texts'
  import DialogHeader from '../ui/DialogHeader.svelte'
  import Modal from '../ui/Modal.svelte'
  import ModelList from './ModelList.svelte'

  /** The models of a bot where they do not open beside a menu. */
  type Props = { agentId: string; name: string; conversationId?: string; own?: ComponentProps<typeof ModelList>['own']; onclose: () => void }
  let { agentId, name, conversationId, own, onclose }: Props = $props()

  const titleId = $props.id()
</script>

<Modal labelledby={titleId} width={420} {onclose}>
  <DialogHeader title={t.inside.modelOf(name)} id={titleId} {onclose} />
  <div class="min-h-0 overflow-y-auto px-3.5 pb-4">
    <ModelList {agentId} {conversationId} {own} />
  </div>
</Modal>
