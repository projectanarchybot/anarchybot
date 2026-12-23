<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import type { Workspace } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import type { IconName } from '../ui/icons'
  import Select from '../ui/Select.svelte'

  type Props = { workspace: Workspace; value: string; icon?: IconName }
  let { workspace, value = $bindable(), icon }: Props = $props()

  const app = useApp()
  /** Not a project: the way to open one more. */
  const ANOTHER = ''

  function choose(chosen: string) {
    if (chosen === ANOTHER) app.openingFolder = true
    else value = chosen
  }
</script>

<Select look="chip" {icon} aria-label={t.folder} {value} onchoose={choose}>
  {#each workspace.projects as project (project.id)}
    <option value={project.id}>{project.name}</option>
  {/each}
  {#if app.owns}<option value={ANOTHER}>{t.projects.open}…</option>{/if}
</Select>
