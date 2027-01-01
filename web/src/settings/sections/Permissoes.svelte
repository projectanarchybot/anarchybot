<script lang="ts">
  import { useApp } from '../../lib/app.svelte'
  import DeedsCard from '../../deeds/DeedsCard.svelte'
  import { showsGroup } from '../groups'
  import RulesCard from '../RulesCard.svelte'
  import StandingCard from '../StandingCard.svelte'
  import WaitCard from '../WaitCard.svelte'
  import type { Part } from './part'

  let { wanted }: Part = $props()

  const app = useApp()
</script>

<RulesCard />
{#if showsGroup(app, 'confianca', wanted)}
  <StandingCard wanted={wanted === 'confianca'} />
  <WaitCard />
{/if}
<DeedsCard />
