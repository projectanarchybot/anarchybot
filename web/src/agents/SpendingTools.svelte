<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { t } from '../lib/page-texts'
  import type { AppTool } from '../lib/protocol'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import SwitchLine from '../ui/SwitchLine.svelte'

  /** Which tools of one app spend credits: asked before each use, below the level that goes ahead. */
  type Props = {
    agentId: string
    connectorId: string
    /** What the person marked; the rest is as the app and the name of the tool say. */
    marked: Record<string, boolean>
    mark: (tool: string, spends: boolean) => void
  }
  let { agentId, connectorId, marked, mark }: Props = $props()

  const app = useApp()
  const asking = new Asking()
  let tools = $state.raw<AppTool[]>()
  let open = $state(false)

  function toggle() {
    open = !open
    if (open) void asking.run(async () => (tools = await app.ask({ type: 'appTools', agentId, connectorId })))
  }
</script>

<Button look="quiet" class="h-10 self-start px-2.5 max-mid:h-11" aria-expanded={open} onclick={toggle}>{t.trust.spending}</Button>
{#if open}
  {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
  <p class="text-13 text-muted">{tools?.length === 0 ? t.trust.noTools : t.trust.spendingHelp}</p>
  {#if tools && tools.length > 0}
    <ul class="flex max-h-60 flex-col overflow-y-auto">
      {#each tools as { name, spends } (name)}
        <li><SwitchLine {name} get={() => marked[name] ?? spends} set={(on) => mark(name, on)} /></li>
      {/each}
    </ul>
  {/if}
{/if}
