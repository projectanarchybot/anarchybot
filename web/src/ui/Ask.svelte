<script lang="ts">
  import type { Snippet } from 'svelte'
  import TitledModal from './TitledModal.svelte'

  type Props = { title: string; onclose: () => void; children: Snippet; actions: Snippet }
  let { title, onclose, children, actions }: Props = $props()
</script>

<!-- One question in a card: a title, what is being decided and the ways out at the end. -->
<TitledModal {title} {onclose}>
  <div class="flex min-h-0 flex-col gap-3.5 overflow-y-auto">{@render children()}</div>
  <div class="flex flex-none flex-wrap items-center justify-end gap-2 pt-1">{@render actions()}</div>
</TitledModal>
