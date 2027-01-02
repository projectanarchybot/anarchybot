<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { t } from '../lib/page-texts'
  import Dialog from '../ui/Dialog.svelte'
  import EnterDialog from './EnterDialog.svelte'
  import RemoveTool from './RemoveTool.svelte'
  import { lookAgain, tools } from './tools.svelte'

  /** One of the list that is installed: the way into it and the way out of it. */
  type Props = { id: string; onclose: () => void }
  let { id, onclose }: Props = $props()

  const app = useApp()
  const words = $derived(t.otherTools)
  const tool = $derived(tools.status?.added.find((one) => one.id === id))
  let entering = $state(false)

  function entered() {
    entering = false
    lookAgain(app)
  }
</script>

{#if tool && entering}
  <EnterDialog {id} engine="acp" name={tool.name} onclose={entered} />
{:else if tool}
  <Dialog title={tool.name} submitLabel={tool.signIn ? words.enter : t.close} {onclose} onsubmit={() => (tool.signIn ? (entering = true) : onclose())}>
    <div class="flex flex-col items-start gap-3.5">
      <p class="text-13 text-muted empty:hidden">{[tool.version && words.version(tool.version), tool.licence, tool.from && words.from(tool.from)].filter(Boolean).join(' · ')}</p>
      {#if tool.unasked}<p class="text-13 text-orange-ink">{words.unasked}</p>{/if}
      {#if !tool.signedIn && !tool.signIn}<p class="text-13 text-muted">{words.noWay}</p>{/if}
      <RemoveTool {tool} onremoved={onclose} />
    </div>
  </Dialog>
{/if}
