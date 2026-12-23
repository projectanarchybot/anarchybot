<script lang="ts">
  import type { Snippet } from 'svelte'
  import { t } from '../lib/page-texts'
  import { why } from '../lib/refusal'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import TitledModal from '../ui/TitledModal.svelte'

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

<TitledModal {title} {onclose}>
  {@render children()}
  {#if failure}<Alert>{failure}</Alert>{/if}
  <div class="flex justify-end gap-2">
    <Button look="quiet" onclick={onclose}>{t.cancel}</Button>
    <Button look="strong" onclick={() => void save()}>{t.inside.save}</Button>
  </div>
</TitledModal>
