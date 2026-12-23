<script lang="ts">
  import { stopwatch } from '../lib/format'
  import { t } from '../lib/page-texts'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Spinner from '../ui/Spinner.svelte'
  import Window from '../ui/Window.svelte'
  import { Pairer } from './pairing.svelte'
  import Qr from './Qr.svelte'

  type Props = { onclose: () => void }
  let { onclose }: Props = $props()

  const pairer = new Pairer()
  const pairing = $derived(pairer.pairing)
  const left = $derived(pairer.left)
  const drawn = $derived(pairer.drawn)
</script>

<Window title={t.places.pair} {onclose}>
  {#if pairer.asking.failure}<Alert>{pairer.asking.failure}</Alert>{/if}
  {#if !pairing}
    {#if pairer.asking.busy}<Spinner label={t.settingsPage.loading} />{/if}
  {:else if !drawn}
    <p class="text-15 text-muted">{t.places.pairNowhere}</p>
  {:else if left === 0}
    <p class="text-15 text-muted" role="status">{t.places.pairOver}</p>
  {:else}
    <div class="flex flex-col items-center gap-4">
      <Qr {drawn} class="size-44" />
      <p class="text-28 font-semibold tabular-nums">{pairing.code.slice(0, 3)} {pairing.code.slice(3)}</p>
      <p class="text-center text-15 leading-[22px] text-muted">{t.places.pairText(stopwatch(left))}</p>
    </div>
  {/if}
  {#snippet actions()}
    <Button look="quiet" onclick={onclose}>{t.close}</Button>
    {#if drawn && left === 0}<Button look="strong" onclick={() => void pairer.make()}>{t.places.pairAgain}</Button>{/if}
  {/snippet}
</Window>
