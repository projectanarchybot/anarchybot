<script lang="ts">
  import { shortSite } from '../sites/kept.svelte'

  let { id, addresses }: { id: string; addresses: string[] } = $props()
</script>

<!-- What the address offers while it is written: the ones opened most, of who writes. -->
<datalist {id}>
  {#each addresses as address (address)}<option value={shortSite(address)}></option>{/each}
</datalist>
