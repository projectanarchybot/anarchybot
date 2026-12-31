<script lang="ts">
  import { onMount } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import { t } from '../lib/page-texts'
  import LinkRow from '../ui/LinkRow.svelte'
  import BinWindow from './BinWindow.svelte'

  const app = useApp()

  let count = $state<number>()
  let open = $state(false)

  // Without it the row only lacks the number.
  onMount(() => void app.ask({ type: 'bin' }).then((entries) => (count = entries.length), () => {}))
</script>

<!-- The way into the bin, on the card of the backup. -->
<LinkRow icon="trash" tone="red" title={t.bin.door} note={count === undefined ? '' : t.bin.count(count)} onclick={() => (open = true)} />
{#if open}<BinWindow onclose={() => (open = false)} counted={(left) => (count = left)} />{/if}
