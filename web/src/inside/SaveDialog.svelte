<script lang="ts">
  import type { Snippet } from 'svelte'
  import { t } from '../lib/page-texts'
  import { why } from '../lib/refusal'
  import Alert from '../ui/Alert.svelte'
  import Dialog from '../ui/Dialog.svelte'

  /** Something chosen in a card, and saved. It stays open with the reason when the server refuses. */
  type Props = { title: string; onsave: () => Promise<unknown>; onclose: () => void; children: Snippet }
  let { title, onsave, onclose, children }: Props = $props()

  let failure = $state<string>()

  async function save() {
    failure = undefined
    try {
      await onsave()
      onclose()
    } catch (error) {
      failure = why(error)
    }
  }
</script>

<Dialog {title} submitLabel={t.inside.save} width={420} {onclose} onsubmit={() => void save()}>
  <div class="flex flex-col gap-4">
    {@render children()}
    {#if failure}<Alert>{failure}</Alert>{/if}
  </div>
</Dialog>
