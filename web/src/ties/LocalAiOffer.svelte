<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { t } from '../lib/page-texts'
  import type { LocalAi } from '../lib/protocol'
  import { newId } from '../lib/route'
  import Alert from '../ui/Alert.svelte'
  import FindingCard from '../ui/FindingCard.svelte'
  import { more } from '../ui/moreIcons'

  /** The AI found on this computer, offered once. */
  const app = useApp()
  const asking = new Asking()
  const words = $derived(t.ties.localAi)

  let found = $state.raw<LocalAi[]>([])
  // Without an answer there is simply nothing to offer.
  void app.ask({ type: 'localAi' }).then(
    (told) => (found = told),
    () => {},
  )

  const use = ({ name, address, models }: LocalAi) =>
    asking.run(async () => {
      await app.change({ type: 'putProvider', id: newId(), name, address, models })
      found = found.filter((one) => one.address !== address)
    })
  const later = ({ address }: LocalAi) => asking.run(async () => (found = await app.ask({ type: 'dismissLocalAi', address })))
</script>

{#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
{#each found as one (one.address)}
  <FindingCard
    icon={more.cpu}
    tone="blue"
    title={words.found(one.name)}
    keep={{ label: words.later, run: () => void later(one), busy: asking.busy }}
    act={{ label: words.use, run: () => void use(one), busy: asking.busy }}
  >
    <p class="text-13 text-muted">{words.help}</p>
  </FindingCard>
{/each}
