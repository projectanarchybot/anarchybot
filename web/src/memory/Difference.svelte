<script lang="ts">
  import CodeLines from '../conversation/CodeLines.svelte'
  import { difference } from '../lib/difference'

  type Props = { before: string; after: string; label: string }
  let { before, after, label }: Props = $props()

  const lines = $derived(difference(before, after))
</script>

<div class="flex-none overflow-hidden rounded-2xl"><CodeLines {lines} {label} wrap /></div>
