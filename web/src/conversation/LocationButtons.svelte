<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import type { Approval } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'

  /** Places after the point of a degree that say a city, a neighbourhood and a street. */
  const PLACES: Record<string, number> = { city: 1, neighbourhood: 2, street: 3 }

  type Props = { approval: Approval; answered: boolean; onrefuse: () => void }
  let { approval, answered, onrefuse }: Props = $props()

  const app = useApp()
  const asking = new Asking()
  let finding = $state(false)
  let blocked = $state(false)

  /** Asked of this device only now, and no finer than the request needs. */
  function share() {
    finding = true
    blocked = false
    const places = PLACES[approval.command ?? ''] ?? PLACES.city!
    const rounded = (degrees: number) => Number(degrees.toFixed(places))
    const refused = () => {
      finding = false
      blocked = true
    }
    if (!navigator.geolocation) return refused()
    navigator.geolocation.getCurrentPosition(
      ({ coords }) => {
        finding = false
        void asking.run(() => app.ask({ type: 'shareLocation', approvalId: approval.id, latitude: rounded(coords.latitude), longitude: rounded(coords.longitude) }))
      },
      refused,
      { maximumAge: 60_000, timeout: 30_000 },
    )
  }
</script>

{#if blocked}<Alert>{t.location.refused}</Alert>{/if}
{#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
<div class="flex justify-between gap-2">
  <Button look="quiet" class="h-11 px-4.5" inert={answered} data-safe onclick={onrefuse}>{t.location.no}</Button>
  <Button look="strong" class="h-11 px-4.5" inert={answered || finding || asking.busy} aria-busy={finding || asking.busy} onclick={share}>
    {t.location.once}
  </Button>
</div>
