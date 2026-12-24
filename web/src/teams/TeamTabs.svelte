<script lang="ts">
  import { t } from '../lib/page-texts'
  import { conversationHref, teamHref } from '../lib/route'
  import Segmented from '../ui/Segmented.svelte'

  type Props = { conversationId: string; value: 'conversation' | 'panel' }
  let { conversationId, value }: Props = $props()

  const options = [
    { value: 'conversation' as const, label: t.teams.conversation },
    { value: 'panel' as const, label: t.teams.panel },
  ]
  const go = (to: 'conversation' | 'panel') => (location.hash = to === 'panel' ? teamHref(conversationId) : conversationHref(conversationId))
</script>

<!-- The two sides of the group of a team. -->
<div class="flex-none">
  <Segmented label={t.teams.sides} {options} bind:value={() => value, go} />
</div>
