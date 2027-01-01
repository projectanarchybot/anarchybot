<script lang="ts">
  import { now } from '../lib/clock.svelte'
  import { monthName, plain, usd } from '../lib/format'
  import type { Spend } from '../lib/protocol'
  import { t } from '../lib/texts'
  import Meter from './Meter.svelte'

  type Props = { spend: Spend; brief?: boolean }
  let { spend, brief = false }: Props = $props()

  const limit = $derived(spend.limitUsd)
  const share = $derived(limit ? spend.usedUsd / limit : 0)
  const title = $derived(t.spendOf(monthName(now())))
</script>

<!-- Named, so that it is a part of the page with a name. -->
<section aria-label={title} class={['flex flex-none flex-col gap-2.5 surface p-4', brief ? 'rounded-[22px]' : 'rounded-[20px]']}>
  <div class="flex items-center justify-between text-13">
    <h2 class="text-muted">{title}</h2>
    <span class="font-medium tabular-nums">
      {#if brief}
        {usd(spend.usedUsd, spend.estimated)} {limit === undefined ? '' : t.outOf(plain(limit))}
      {:else if limit !== undefined}
        {Math.round(share * 100)}%
      {/if}
    </span>
  </div>
  {#if !brief}
    <p class="flex items-baseline gap-2 text-22 font-semibold tabular-nums">
      {usd(spend.usedUsd, spend.estimated)}
      {#if limit !== undefined}<span class="text-13 font-normal tracking-normal text-muted">{t.outOf(plain(limit))}</span>{/if}
    </p>
  {/if}
  {#if limit !== undefined}<Meter value={share} bars={brief ? 40 : 30} />{/if}
</section>
