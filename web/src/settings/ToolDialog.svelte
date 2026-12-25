<script lang="ts">
  import { computerSaid } from '../lib/computer'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { t } from '../lib/page-texts'
  import Alert from '../ui/Alert.svelte'
  import Command from '../ui/Command.svelte'
  import Dialog from '../ui/Dialog.svelte'
  import RemoveTool from './RemoveTool.svelte'
  import { tools } from './tools.svelte'

  /** One of the list that is installed: how to sign it in, and the way out of it. */
  type Props = { id: string; onclose: () => void }
  let { id, onclose }: Props = $props()

  const app = useApp()
  const computer = $derived(computerSaid(app.workspace))
  const asking = new Asking()
  const words = $derived(t.otherTools)
  const tool = $derived(tools.status?.added.find((one) => one.id === id))

  /** Asks the server to look, and stays open while it is not signed in. */
  async function check() {
    if (!tool?.signIn) return onclose()
    await asking.run(() => tools.ask(app, { type: 'tools', look: true }))
  }
</script>

{#if tool}
  <Dialog title={tool.name} submitLabel={tool.signIn ? t.accounts.check : t.close} busy={asking.busy} {onclose} onsubmit={() => void check()}>
    <div class="flex flex-col items-start gap-3.5">
      {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
      <p class="text-13 text-muted">{[tool.version && words.version(tool.version), tool.licence, tool.from && words.from(tool.from)].filter(Boolean).join(' · ')}</p>
      {#if tool.unasked}<p class="text-13 text-orange-ink">{words.unasked}</p>{/if}
      {#if tool.signIn}
        <p class="text-13 text-muted">{t.accounts.signIn(computer.of)}</p>
        <div class="self-stretch"><Command command={tool.signIn} /></div>
      {/if}
      <RemoveTool {tool} onremoved={onclose} />
    </div>
  </Dialog>
{/if}
