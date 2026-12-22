<script lang="ts">
  import { useApp } from './lib/app.svelte'
  import { t } from './lib/page-texts'
  import type { Workspace } from './lib/protocol'
  import { AGENTS, SKILLS } from './lib/route'
  import Segmented from './ui/Segmented.svelte'

  type Props = { workspace: Workspace; fill?: boolean }
  let { workspace, fill = false }: Props = $props()

  const app = useApp()
</script>

<!-- The agents and what they know are two sides of one section. -->
<Segmented
  label={t.kinds.label}
  {fill}
  options={[
    { value: 'agents', label: t.kinds.agents },
    { value: 'skills', label: t.skills.title, count: workspace.skillProposals },
  ]}
  bind:value={() => (app.route.page === 'skills' ? 'skills' : 'agents'), (kind) => (location.hash = kind === 'skills' ? SKILLS : AGENTS)}
/>
