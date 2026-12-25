<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { t } from '../lib/page-texts'
  import type { Arrival } from '../lib/protocol'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import { more } from '../ui/moreIcons'
  import Window from '../ui/Window.svelte'
  import PlaceRow from './PlaceRow.svelte'

  type Props = { arrivals: Arrival[] }
  let { arrivals }: Props = $props()

  const app = useApp()
  const asking = new Asking()
  /** Closed without an answer: who came still waits, and may type the code of the program. */
  let left = $state.raw<string[]>([])
  const one = $derived(arrivals.find((arrival) => !left.includes(arrival.id)))

  /** The kind of the device, by the system its browser speaks of. */
  function device({ device }: Arrival): string {
    const kinds: Partial<Record<string, string>> = t.arrival.device
    return kinds[device.split(' · ').at(-1) ?? ''] ?? t.arrival.otherDevice
  }

  const answer = (id: string, yes: boolean) => void asking.run(() => app.ask({ type: 'answerArrival', id, yes }))
</script>

{#if one}
  <Window title={t.arrival.title} onclose={() => (left = [...left, one.id])} onsubmit={() => answer(one.id, true)}>
    <ul class="flex flex-col">
      <PlaceRow title={device(one)} detail={one.near ? t.arrival.near(one.near) : t.arrival.now}>
        {#snippet start()}<IconTile icon={more.smartphone} tone="violet" />{/snippet}
      </PlaceRow>
    </ul>
    <!-- It may open while the person is typing: the focus is on no button, so that no key answers for them. -->
    <p class="text-15 leading-[22px] text-muted outline-none" tabindex="-1" data-autofocus>{t.arrival.text}</p>
    {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
    {#snippet actions()}
      <Button look="quiet" onclick={() => answer(one.id, false)}>{t.arrival.notMine}</Button>
      <Button look="strong" type="submit" aria-busy={asking.busy}>{t.arrival.mine}</Button>
    {/snippet}
  </Window>
{/if}
