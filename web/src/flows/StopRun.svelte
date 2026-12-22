<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import type { FlowRun } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import Button from '../ui/Button.svelte'

  /** Stops a flow that is running. `short` beside a title, where the flow is already named. */
  type Props = { run: FlowRun; short?: boolean; class?: string }
  let { run, short = false, class: extra }: Props = $props()

  const app = useApp()

  // A refusal is already logged by the connection, and the flow stays as it was.
  const stop = () => void app.ask({ type: 'stopFlow', runId: run.id }).catch(() => {})
</script>

{#if run.state === 'running' && app.participates}
  <Button class={extra} aria-label={short ? t.flows.stop : undefined} onclick={stop}>{short ? t.stopHere : t.flows.stop}</Button>
{/if}
