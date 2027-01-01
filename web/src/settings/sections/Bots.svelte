<script lang="ts">
  import { useApp } from '../../lib/app.svelte'
  import PaceCard from '../general/PaceCard.svelte'
  import RunningCard from '../general/RunningCard.svelte'
  import type { Part } from './part'

  let { general }: Part = $props()

  const app = useApp()
</script>

{#if app.owns}
  {#if general.now?.pace}<PaceCard {general} state={general.now.pace} />{/if}
  {#if general.now?.program}<RunningCard {general} running={general.now.running ?? []} />{/if}
{/if}
