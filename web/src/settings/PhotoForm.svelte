<script lang="ts">
  import type { Snippet } from 'svelte'
  import { t } from '../lib/page-texts'
  import DialogHeader from '../ui/DialogHeader.svelte'
  import Modal from '../ui/Modal.svelte'
  import CropPhoto from './CropPhoto.svelte'
  import type { PhotoChoice } from './photoChoice.svelte'
  import YouActions from './YouActions.svelte'

  /** A window with a picture among its fields, which goes over to cutting the picture and back. */
  type Props = { choice: PhotoChoice; title: string; busy: boolean; onclose: () => void; onsave: () => void; children: Snippet }
  let { choice, title, busy, onclose, onsave, children }: Props = $props()

  const titleId = $props.id()

  function save(event: SubmitEvent) {
    event.preventDefault()
    onsave()
  }
</script>

<!-- Closing gives up what was not saved, as the other windows do. Escape goes back from the photo first. -->
<Modal labelledby={titleId} width={420} onclose={() => (choice.cropping ? choice.leave() : onclose())}>
  {#if choice.cropping}
    <DialogHeader id={titleId} title={t.youCard.adjust} onclose={() => choice.leave()} />
    <CropPhoto source={choice.cropping} onuse={(bytes) => choice.use(bytes)} oncancel={() => choice.leave()} onfail={() => choice.fail()} />
  {:else}
    <DialogHeader id={titleId} {title} {onclose} />
    <form class="flex min-h-0 flex-col" novalidate onsubmit={save}>
      <div class="flex min-h-0 flex-col gap-4 overflow-y-auto px-6 pb-4 max-mid:px-5">
        {@render children()}
      </div>
      <YouActions label={t.form.save} {busy} oncancel={onclose} />
    </form>
  {/if}
</Modal>
