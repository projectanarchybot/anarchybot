<script lang="ts">
  import { AGENTS, CHART } from '../lib/route'
  import { t } from '../lib/page-texts'
  import Segmented from '../ui/Segmented.svelte'

  type Props = { view: 'list' | 'chart'; fill?: boolean }
  let { view, fill = false }: Props = $props()
</script>

<Segmented
  label={t.team.view}
  {fill}
  options={[
    { value: 'list', label: t.team.list },
    { value: 'chart', label: t.team.chart },
  ]}
  bind:value={() => view, (chosen) => (location.hash = chosen === 'chart' ? CHART : AGENTS)}
/>
