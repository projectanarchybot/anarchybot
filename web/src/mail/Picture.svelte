<script lang="ts">
  import DialogHeader from '../ui/DialogHeader.svelte'
  import Modal from '../ui/Modal.svelte'

  let { name, src, onclose }: { name: string; src: string; onclose: () => void } = $props()

  const titleId = $props.id()
</script>

<!-- A picture that came with an e-mail, seen inside the program. -->
<Modal labelledby={titleId} width={760} {onclose}>
  <DialogHeader title={name} id={titleId} {onclose} />
  <div class="min-h-0 overflow-y-auto px-6 pb-6 max-mid:px-5"><img class="mx-auto max-w-full rounded-2xl" {src} alt={name} /></div>
</Modal>
