<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { modelName } from '../lib/page-agents'
  import { t } from '../lib/page-texts'
  import type { ModelChange } from '../lib/protocol'
  import { more } from '../ui/moreIcons'
  import Happened from './Happened.svelte'

  let { changes }: { changes: ModelChange[] } = $props()

  const app = useApp()
</script>

{#each changes as change (change.at)}
  <Happened icon={more.cpu} text={t.inside.uses(app.agent(change.agentId).name)} strong={modelName(change.model, app.workspace)} capital />
{/each}
