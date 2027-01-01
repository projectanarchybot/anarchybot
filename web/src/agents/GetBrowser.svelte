<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import type { BrowserSaid } from '../lib/browserSaid'
  import Button from '../ui/Button.svelte'

  type Props = { said: BrowserSaid }
  let { said }: Props = $props()

  const app = useApp()
</script>

<!-- What is of the computer of the server is for its owner to ask. -->
{#if said.button && !app.workspace?.me}
  <li><Button class="h-11 w-full" onclick={() => void app.ask({ type: 'getBrowser' })}>{said.button}</Button></li>
{/if}
