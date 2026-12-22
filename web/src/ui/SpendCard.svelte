<script lang="ts">
  import { now } from '../lib/clock.svelte'
  import { monthName, plain, usd } from '../lib/format'
  import type { Spend } from '../lib/protocol'
  import { t } from '../lib/texts'
  import Meter from './Meter.svelte'

  type Props = { spend: Spend; brief?: boolean }
  let { spend, brief = false }: Props = $props()

  const share = $derived(spend.limitUsd > 0 ? spend.usedUsd / spend.limitUsd : 0)
</script>

<section class={['flex flex-none flex-col gap-2.5 border border-line bg-panel p-4', brief ? 'rounded-[22px]' : 'rounded-[20px]']}>
  <div class="flex items-center justify-between text-13">
    <h2 class="text-muted">{t.spendOf(monthName(now()))}</h2>
    <span class="font-medium tabular-nums">
      {brief ? `${usd(spend.usedUsd)} ${t.outOf(plain(spend.limitUsd))}` : `${Math.round(share * 100)}%`}
    </span>
  </div>
  {#if !brief}
    <p class="flex items-baseline gap-2 text-22 font-semibold tabular-nums">
      {usd(spend.usedUsd)} <span class="text-13 font-normal tracking-normal text-muted">{t.outOf(plain(spend.limitUsd))}</span>
    </p>
  {/if}
  <Meter value={share} bars={brief ? 40 : 30} />
</section>
