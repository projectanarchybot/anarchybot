<script lang="ts">
  import type { Snippet } from 'svelte'
  import type { Asking } from '../lib/asking.svelte'
  import { t } from '../lib/page-texts'
  import Alert from './Alert.svelte'
  import Button from './Button.svelte'
  import TitledModal from './TitledModal.svelte'

  /** A yes that asks the server: what it says, and nothing to run while it may not be said. */
  type Accept = { label: string; asking: Asking; run: (() => void) | undefined }
  /** The ways out: the usual two, of a yes beside Cancel, or others of the question's own. */
  type Props = { title: string; onclose: () => void; children: Snippet } & ({ actions: Snippet; accept?: never } | { actions?: never; accept: Accept })
  let { title, onclose, children, actions, accept }: Props = $props()
</script>

<!-- One question in a card: a title, what is being decided and the ways out at the end. -->
<TitledModal {title} {onclose}>
  <div class="flex min-h-0 flex-col gap-3.5 overflow-y-auto">
    {@render children()}
    {#if accept?.asking.failure}<Alert>{accept.asking.failure}</Alert>{/if}
  </div>
  <div class="flex flex-none flex-wrap items-center justify-end gap-2 pt-1">
    {#if accept}
      <Button look="quiet" onclick={onclose}>{t.cancel}</Button>
      <Button look="strong" class="h-10 px-4.5" aria-busy={accept.asking.busy} onclick={accept.run}>{accept.label}</Button>
    {:else}
      {@render actions?.()}
    {/if}
  </div>
</TitledModal>
