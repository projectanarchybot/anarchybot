<script lang="ts">
  import { useApp } from '../../lib/app.svelte'
  import OfferCard from '../OfferCard.svelte'

  const app = useApp()
</script>

<!-- With no bot there is nobody to offer anything. -->
{#if app.participates && app.assistantId}<OfferCard />{/if}
