<script lang="ts">
  import { stripOf } from '../flows/flow'
  import { narrow, useApp } from '../lib/app.svelte'
  import type { FlowRun } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import Strip from '../ui/Strip.svelte'

  /** Where the flow of a conversation is, step by step, under its title. */
  type Props = { run: FlowRun }
  let { run }: Props = $props()

  const app = useApp()
</script>

<section class="px-6 pb-4 max-mid:px-4 max-mid:pt-1.5 max-mid:pb-3.5" aria-label={run.name}>
  <Strip items={stripOf(run, (id) => app.agent(id), t.strip, app.workspace?.live)} label={run.name} small={narrow.current} />
</section>
