<script lang="ts">
  import { onMount } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { now } from '../lib/clock.svelte'
  import { stopwatch } from '../lib/format'
  import { t } from '../lib/page-texts'
  import type { Pairing } from '../lib/protocol'
  import { qr } from '../lib/qr'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Spinner from '../ui/Spinner.svelte'
  import Window from '../ui/Window.svelte'

  type Props = { onclose: () => void }
  let { onclose }: Props = $props()

  const app = useApp()
  const asking = new Asking()

  let pairing = $state.raw<Pairing & { until: number }>()

  async function make() {
    await asking.run(async () => {
      const made = await app.ask({ type: 'pair' })
      pairing = { ...made, until: Date.now() + made.seconds * 1000 }
    })
  }
  onMount(() => void make())

  const left = $derived(pairing ? Math.max(0, pairing.until - now()) : 0)
  const drawn = $derived(pairing?.url === undefined ? undefined : qr(pairing.url))
</script>

<Window title={t.places.pair} {onclose}>
  {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
  {#if !pairing}
    {#if asking.busy}<Spinner label={t.settingsPage.loading} />{/if}
  {:else if !drawn}
    <p class="text-15 text-muted">{t.places.pairNowhere}</p>
  {:else if left === 0}
    <p class="text-15 text-muted" role="status">{t.places.pairOver}</p>
  {:else}
    <div class="flex flex-col items-center gap-4">
      <!-- Dark on light in both themes, as a camera expects. -->
      <div class="rounded-[18px] border border-line bg-white p-3.5">
        <svg class="size-44" viewBox="0 0 {drawn.size} {drawn.size}" shape-rendering="crispEdges" role="img" aria-label={t.places.pairQr}>
          <path d={drawn.path} fill="#101214" />
        </svg>
      </div>
      <p class="text-28 font-semibold tabular-nums">{pairing.code.slice(0, 3)} {pairing.code.slice(3)}</p>
      <p class="text-center text-15 leading-[22px] text-muted">{t.places.pairText(stopwatch(left))}</p>
    </div>
  {/if}
  {#snippet actions()}
    <Button look="quiet" onclick={onclose}>{t.close}</Button>
    {#if drawn && left === 0}<Button look="strong" onclick={() => void make()}>{t.places.pairAgain}</Button>{/if}
  {/snippet}
</Window>
