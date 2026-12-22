<script lang="ts">
  import { usd } from '../lib/format'
  import { t } from '../lib/page-texts'
  import AgentName from './AgentName.svelte'
  import { share, type Row } from './rows'

  type Props = { rows: Row[] }
  let { rows }: Props = $props()

  function detail(row: Row): string {
    const answers = t.usagePage.answerCount(row.turns)
    const used = share(row)
    return used === undefined ? answers : `${answers}, ${t.usagePage.shareOfLimit(Math.round(used * 100))}`
  }
</script>

<!-- The table of a wide screen, as a list where the columns do not fit. -->
<ul class="flex flex-col gap-3.5" aria-label={t.usagePage.byAgent}>
  {#each rows as row (row.agent?.id ?? '')}
    <li class="flex items-center gap-3">
      <span class="flex min-w-0 flex-1"><AgentName agent={row.agent} detail={detail(row)} /></span>
      <span class="flex-none font-semibold tabular-nums">{usd(row.spentUsd, row.estimated)}</span>
    </li>
  {/each}
</ul>
