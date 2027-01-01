<script lang="ts" module>
  import { lazy } from '../lib/lazy'

  const warning = lazy(() => import('./SecretWarning.svelte'))
</script>

<script lang="ts">
  import { untrack } from 'svelte'
  import type { Held } from './held.svelte'

  let { held }: { held: Held } = $props()

  // Left behind unanswered, what was written goes back as it was.
  $effect(() => {
    const mine = held
    return () => untrack(() => mine.now && mine.cancel())
  })
</script>

{#if held.now}
  {#await warning() then { default: SecretWarning }}<SecretWarning {held} />{/await}
{/if}
