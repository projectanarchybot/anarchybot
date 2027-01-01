<script lang="ts" module>
  import { lazy } from '../lib/lazy'

  const markDialog = lazy(() => import('./MarkDialog.svelte'))
</script>

<script lang="ts">
  /** The dialog that marks points on a photo, fetched only when it is first asked for. */
  import type { ComponentProps } from 'svelte'
  import type MarkDialog from './MarkDialog.svelte'

  const props: ComponentProps<typeof MarkDialog> = $props()
</script>

{#await markDialog() then { default: Dialog }}<Dialog {...props} />{/await}
