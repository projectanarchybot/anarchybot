<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import type { BrowserSaid } from '../lib/browserSaid'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'

  type Props = { said: BrowserSaid }
  let { said }: Props = $props()

  const app = useApp()
  const asking = new Asking()
</script>

<!-- What is of the computer of the server is for its owner to ask. -->
{#if said.button && !app.workspace?.me}
  <li class="flex flex-col gap-2">
    <Button class="h-11 w-full" aria-busy={asking.busy} onclick={() => void asking.run(() => app.ask({ type: 'getBrowser' }))}>{said.button}</Button>
    {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
  </li>
{/if}
