<script lang="ts">
  import { t } from '../lib/page-texts'
  import Button from './Button.svelte'
  import IconTile from './IconTile.svelte'
  import type { IconName } from './icons'
  import Modal from './Modal.svelte'

  type Props = {
    icon: IconName
    title: string
    text: string
    confirmLabel: string
    cancelLabel?: string
    onconfirm: () => void
    oncancel: () => void
  }
  let { icon, title, text, confirmLabel, cancelLabel = t.cancel, onconfirm, oncancel }: Props = $props()

  const titleId = $props.id()
</script>

<!-- Asks before something that cannot be taken back. The focus starts on the way that keeps things. -->
<Modal labelledby={titleId} width={400} onclose={oncancel}>
  <div class="flex flex-col items-start gap-4.5 p-6">
    <IconTile {icon} tone="red" size={44} />
    <div class="flex flex-col gap-1.5">
      <h2 class="text-18 font-semibold" id={titleId}>{title}</h2>
      <p class="text-muted">{text}</p>
    </div>
    <div class="flex gap-2 pt-3">
      <Button look="danger" onclick={onconfirm}>{confirmLabel}</Button>
      <Button look="quiet" data-autofocus onclick={oncancel}>{cancelLabel}</Button>
    </div>
  </div>
</Modal>
