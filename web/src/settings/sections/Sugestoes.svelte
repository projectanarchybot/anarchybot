<script lang="ts">
  import { useApp } from '../../lib/app.svelte'
  import OfferCard from '../OfferCard.svelte'
  import type { Part } from './part'

  // Every section is given the same, and this one needs none of it.
  let {}: Part = $props()

  const app = useApp()
</script>

<!-- With no bot there is nobody to offer anything. -->
{#if app.participates && app.assistantId}
  <div class="flex max-w-160 flex-col gap-3.5"><OfferCard /></div>
{/if}
