<script module lang="ts">
  import { lazy } from '../lib/lazy'

  // The emulator of the terminal is big, so it comes only when a terminal is opened.
  const terminalPanel = lazy(() => import('../terminal/TerminalPanel.svelte'))
</script>

<script lang="ts">
  import type { PanelName } from '../lib/route'
  import PreviewPanel from '../preview/PreviewPanel.svelte'

  let { name }: { name: PanelName } = $props()
</script>

{#if name === 'preview'}
  <PreviewPanel />
{:else}
  {#await terminalPanel() then { default: TerminalPanel }}<TerminalPanel />{/await}
{/if}
