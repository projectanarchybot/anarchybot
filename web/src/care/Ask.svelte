<script lang="ts">
  import type { Snippet } from 'svelte'
  import { t } from '../lib/page-texts'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Modal from '../ui/Modal.svelte'

  type Props = {
    title: string
    confirmLabel: string
    onconfirm: () => void
    onclose: () => void
    failure?: string
    children: Snippet
  }
  let { title, confirmLabel, onconfirm, onclose, failure, children }: Props = $props()

  const titleId = $props.id()
</script>

<!-- A short question with what it takes to answer, and the two ways out. -->
<Modal labelledby={titleId} width={420} {onclose}>
  <form
    class="flex min-h-0 flex-col gap-4 overflow-y-auto p-6"
    onsubmit={(event) => {
      event.preventDefault()
      onconfirm()
    }}
  >
    <h2 class="text-20 leading-[27px] font-semibold" id={titleId}>{title}</h2>
    {@render children()}
    {#if failure}<Alert>{failure}</Alert>{/if}
    <div class="flex justify-end gap-2 pt-1">
      <Button look="quiet" class="h-10 px-4.5" data-autofocus onclick={onclose}>{t.cancel}</Button>
      <Button look="strong" class="h-10 px-4.5" type="submit">{confirmLabel}</Button>
    </div>
  </form>
</Modal>
