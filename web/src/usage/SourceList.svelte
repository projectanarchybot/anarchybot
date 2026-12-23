<script lang="ts">
  import { usd } from '../lib/format'
  import type { MonthUsage, SourceUsage } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import type { IconName } from '../ui/icons'
  import IconTile from '../ui/IconTile.svelte'
  import Meter from '../ui/Meter.svelte'

  type Props = { usage: MonthUsage }
  let { usage }: Props = $props()

  const LOOKS: Record<SourceUsage['source'], { icon: IconName; tone: 'blue' | 'orange' | 'violet' }> = {
    conversation: { icon: 'messageCircle', tone: 'blue' },
    unattended: { icon: 'alarmClock', tone: 'orange' },
    team: { icon: 'users', tone: 'violet' },
  }
</script>

<!-- What kind of asking the money of the month went to. A phone puts the bar under the words. -->
{#if usage.sources.length > 0}
  <section class="card flex-none gap-3! max-mid:rounded-3xl!">
    <h2 class="text-16 font-semibold">{t.usagePage.sources}</h2>
    <ul class="flex flex-col gap-1">
      {#each usage.sources as one (one.source)}
        {const look = $derived(LOOKS[one.source])}
        {const words = $derived(t.usagePage.source[one.source])}
        <li class="flex min-h-14 flex-wrap items-center gap-x-3.5 gap-y-2 py-1">
          <IconTile {...look} />
          <div class="min-w-0 flex-1 mid:w-58 mid:flex-none">
            <p class="leading-5 font-semibold">{words.title}</p>
            <p class="text-13 leading-[18px] text-muted">{words.note}</p>
          </div>
          <div class="order-last w-full mid:order-none mid:w-auto mid:flex-1">
            <Meter value={usage.spentUsd ? one.spentUsd / usage.spentUsd : 0} bars={40} height={14} color="var(--{look.tone})" />
          </div>
          <p class="min-w-20 text-right font-semibold tabular-nums">{usd(one.spentUsd, one.estimated)}</p>
        </li>
      {/each}
    </ul>
  </section>
{/if}
