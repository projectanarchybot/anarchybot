<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { t } from '../lib/page-texts'
  import { conversationHref, teamHref, teamPerformanceHref } from '../lib/route'
  import Segmented from '../ui/Segmented.svelte'

  type Side = 'conversation' | 'panel' | 'performance'
  type Props = { conversationId: string; value: Side }
  let { conversationId, value }: Props = $props()

  const sides: Record<Side, (id: string) => string> = { conversation: conversationHref, panel: teamHref, performance: teamPerformanceHref }
  const app = useApp()
  // How it did is not told to who only looks, nor to who came from outside.
  const options = $derived(
    (['conversation', 'panel', ...(app.participates ? (['performance'] as const) : [])] as Side[]).map((value) => ({ value, label: t.teams[value] })),
  )
  const go = (to: Side) => (location.hash = sides[to](conversationId))
</script>

<!-- The sides of the group of a team. -->
<div class="flex-none">
  <Segmented label={t.teams.sides} {options} bind:value={() => value, go} />
</div>
