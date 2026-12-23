<script lang="ts">
  import type { Agent } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import Field from '../ui/Field.svelte'
  import Select from '../ui/Select.svelte'

  /** `none` is what choosing no bot says; without it, one has to be chosen. */
  type Props = { bots: Agent[]; value: string; none?: string }
  let { bots, value = $bindable(), none }: Props = $props()
</script>

<Field label={t.board.who}>
  {#snippet children(field)}
    <Select class="w-full" {...field} {value} onchoose={(chosen) => (value = chosen)}>
      {#if none !== undefined}<option value="">{none}</option>{/if}
      {#each bots as bot (bot.id)}<option value={bot.id}>{bot.name}</option>{/each}
    </Select>
  {/snippet}
</Field>
