<script lang="ts">
  import type { Team, Workspace } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import Performance from '../performance/Performance.svelte'
  import type { Period } from '../performance/summary'
  import TeamHeader from './TeamHeader.svelte'

  type Props = { workspace: Workspace; team: Team }
  let { workspace, team }: Props = $props()

  let period = $state<Period>('week')
</script>

<main class="flex min-h-0 min-w-0 flex-1 flex-col overflow-y-auto mid:rounded-[24px] mid:surface">
  <TeamHeader {workspace} {team} side="performance" note={period === 'week' ? t.performance.sinceMonday : t.performance.sinceFirst} />
  <div class="px-7 pb-6 max-mid:px-3">
    <Performance {workspace} conversationId={team.conversationId} bind:period />
  </div>
</main>
