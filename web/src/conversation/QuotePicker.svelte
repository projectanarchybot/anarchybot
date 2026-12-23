<script lang="ts">
  import { t } from '../lib/page-texts'
  import IconButton from '../ui/IconButton.svelte'
  import Modal from '../ui/Modal.svelte'

  type Props = { pieces: string[]; onpick: (piece: string) => void; onclose: () => void }
  let { pieces, onpick, onclose }: Props = $props()

  const titleId = $props.id()
</script>

<!-- One press takes a piece, so that nobody has to select words with a finger. -->
<Modal labelledby={titleId} {onclose} width={480}>
  <header class="flex flex-none items-center gap-3 px-6 pt-5.5 pb-3 max-mid:px-5 max-mid:pt-4">
    <h2 class="min-w-0 flex-1 text-20 font-semibold" id={titleId}>{t.conversing.pick}</h2>
    <IconButton icon="x" label={t.close} look="outline" size={44} onclick={onclose} />
  </header>
  <ul class="flex min-h-0 flex-col gap-1 overflow-y-auto px-3 pb-4">
    {#each pieces as piece (piece)}
      <li>
        <button
          type="button"
          class="min-h-12 w-full rounded-2xl px-3.5 py-2.5 text-left [overflow-wrap:anywhere] hover:bg-field focus-visible:bg-field"
          onclick={() => {
            onclose()
            onpick(piece)
          }}>{piece}</button
        >
      </li>
    {/each}
  </ul>
</Modal>
