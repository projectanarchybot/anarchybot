<script lang="ts">
  import { t } from '../lib/page-texts'
  import type { AutomationPlan, Gather } from '../lib/protocol'
  import { more } from '../ui/moreIcons'
  import Select from '../ui/Select.svelte'
  import Block from './Block.svelte'

  type Props = { draft: AutomationPlan }
  let { draft }: Props = $props()

  const words = $derived(t.automations)
  const items = $derived([{ name: words.noGather, chosen: () => void delete draft.gather }])
</script>

<Block label={words.gathered} tone="yellow" icon={more.inbox} {items}>
  <span>{words.gatherWait}</span>
  <Select look="word" aria-label={words.gatherWait} value={draft.gather ?? 'hour'} onchoose={(gather) => (draft.gather = gather as Gather)}>
    {#each Object.entries(words.gathers) as [gather, name] (gather)}
      <option value={gather}>{name}</option>
    {/each}
  </Select>
  <span>{words.once}</span>
</Block>
