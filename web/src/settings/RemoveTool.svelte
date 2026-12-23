<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import type { ToolInfo } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import Alert from '../ui/Alert.svelte'
  import RemoveButton from '../ui/RemoveButton.svelte'
  import { tools } from './tools.svelte'

  type Props = { tool: ToolInfo; onremoved: () => void }
  let { tool, onremoved }: Props = $props()

  const app = useApp()
  const asking = new Asking()
  const words = $derived(t.otherTools)

  async function remove() {
    if (await asking.run(() => tools.ask(app, { type: 'removeTool', id: tool.id }))) onremoved()
  }
</script>

{#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
<RemoveButton class="h-10 self-start px-4.5 max-mid:h-11" label={words.remove} title={words.removeTitle(tool.name)} text={words.removeText} onremove={() => void remove()} />
