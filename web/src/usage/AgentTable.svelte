<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { modelName } from '../lib/page-agents'
  import { workTime } from '../lib/page-format'
  import { t } from '../lib/page-texts'
  import { engineName } from '../lib/texts'
  import Meter from '../ui/Meter.svelte'
  import AgentName from './AgentName.svelte'
  import { type Row, share, spentOf } from './rows'

  type Props = { rows: Row[] }
  let { rows }: Props = $props()

  const app = useApp()
</script>

<table class="w-full border-collapse tabular-nums" aria-label={t.usagePage.byAgent}>
  <thead>
    <tr class="border-b border-line text-13 text-muted">
      <th scope="col" class="h-9 px-1 text-left text-16 font-semibold text-ink">{t.usagePage.byAgent}</th>
      <th scope="col" class="px-3 text-right font-normal">{t.usagePage.answers}</th>
      <th scope="col" class="px-3 text-right font-normal">{t.usagePage.time}</th>
      <th scope="col" class="px-3 text-right font-normal">{t.usagePage.spentColumn}</th>
      <th scope="col" class="px-1 text-right font-normal">{t.usagePage.ofLimit}</th>
    </tr>
  </thead>
  <tbody>
    {#each rows as row (row.agent?.id ?? '')}
      {const used = $derived(share(row))}
      <tr class="h-16 border-b border-line last:border-b-0">
        <th scope="row" class="max-w-0 px-1">
          <AgentName agent={row.agent} detail={row.agent ? [engineName(row.agent, app.workspace), modelName(row.agent.model, app.workspace)].filter(Boolean).join(', ') : ''} />
        </th>
        <td class="px-3 text-right">{row.turns}</td>
        <td class="px-3 text-right whitespace-nowrap text-muted">{workTime(row.tookMs)}</td>
        <td class="px-3 text-right font-semibold whitespace-nowrap">{spentOf(row)}</td>
        <td class="px-1 text-13 whitespace-nowrap text-muted">
          <span class="flex items-center justify-end gap-2.5">
            {#if used === undefined}
              {t.form.noLimit}
            {:else}
              <span class="w-[70px]"><Meter value={used} bars={10} height={14} color="var(--{row.agent?.color ?? 'blue'})" /></span>
              <span class="w-9 text-right">{Math.round(used * 100)}%</span>
            {/if}
          </span>
        </td>
      </tr>
    {/each}
  </tbody>
</table>
