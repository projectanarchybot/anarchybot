<script lang="ts">
  import { list } from '../lib/format'
  import { t } from '../lib/page-texts'
  import type { MovePlan } from '../lib/protocol'

  /** What a move does not carry, which is typed again on the other computer. */
  type Props = { again: MovePlan['typedAgain'] }
  let { again }: Props = $props()

  type Group = [what: string, names: string[]]
  const groups = $derived(([
    [t.move.secrets, again.secrets],
    [t.move.passwords, again.passwords.map((site) => new URL(site).host)],
    [t.move.card, again.card ? [again.card] : []],
    [t.move.services, again.services],
    [t.move.connectors, again.connectors],
    [t.move.routines, again.routines],
    [t.move.items, again.items],
    [t.move.bot, again.bot ? [again.bot] : []],
    [t.move.number, again.number ? [again.number] : []],
    // Where it is kept is an address, which no screen shows: its name says enough.
    [t.elsewhere.title, again.elsewhere ? [''] : []],
  ] satisfies Group[]).filter(([, names]) => names.length > 0))
</script>

{#if groups.length > 0}
  <div class="flex flex-col gap-1">
    <h3 class="font-semibold">{t.move.typeAgain}</h3>
    {#each groups as [what, names] (what)}
      <p class="[overflow-wrap:anywhere]">{what}{#if names.some(Boolean)}: {list(names)}{/if}</p>
    {/each}
  </div>
{/if}
