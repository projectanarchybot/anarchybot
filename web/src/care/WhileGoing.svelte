<script lang="ts">
  import type { Snippet } from 'svelte'
  import { t } from '../lib/page-texts'
  import Alert from '../ui/Alert.svelte'

  let {
    failure,
    going,
    children,
  }: {
    failure: string | undefined
    /** Going back was asked, and there is nothing left to choose. */
    going: boolean
    children: Snippet
  } = $props()
</script>

{#if failure}<Alert>{failure}</Alert>{/if}
{#if going}
  <p role="status">{t.care.moments.going}</p>
{:else}
  {@render children()}
{/if}
