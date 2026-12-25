<script lang="ts">
  import { changeable } from '../lib/agents'
  import { useApp } from '../lib/app.svelte'
  import { t } from '../lib/page-texts'
  import type { Workspace } from '../lib/protocol'
  import RowMenu from '../ui/RowMenu.svelte'
  import ChangeDialog from './ChangeDialog.svelte'
  import PauseDialog from './PauseDialog.svelte'

  type Props = { workspace: Workspace }
  let { workspace }: Props = $props()

  const app = useApp()
  const paused = $derived(changeable(workspace.agents).filter((one) => one.pausedUntil !== undefined))
  let open = $state<'pause' | 'change'>()

  const items = $derived([
    { name: t.teamCare.pauseMenu, chosen: () => (open = 'pause') },
    ...(paused.length > 0
      ? [{ name: t.teamCare.resumeAll, chosen: () => void app.ask({ type: 'pause', agentIds: paused.map((one) => one.id) }) }]
      : []),
    { name: t.teamCare.changeSeveral, chosen: () => (open = 'change') },
  ])
</script>

<!-- The team: what is done to the bots together, beside the way to a new one. -->
<RowMenu icon="users" label={t.teamCare.together} size={32} iconSize={16} {items} />
{#if open === 'pause'}<PauseDialog {workspace} onclose={() => (open = undefined)} />{/if}
{#if open === 'change'}<ChangeDialog {workspace} onclose={() => (open = undefined)} />{/if}
