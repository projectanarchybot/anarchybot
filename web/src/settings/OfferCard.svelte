<script lang="ts">
  import { onMount } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { t } from '../lib/page-texts'
  import type { Offering, Often } from '../lib/protocol'
  import Alert from '../ui/Alert.svelte'
  import Segmented from '../ui/Segmented.svelte'
  import Switch from '../ui/Switch.svelte'
  import SettingsCard from './SettingsCard.svelte'

  /** Whether the main bot offers help by itself, and how often. */
  const app = useApp()
  const asking = new Asking()
  let offering = $state.raw<Offering>()

  /** How many a day each choice lets through, as the server counts them. */
  const TIMES: Record<Often, number> = { calm: 1, normal: 3, active: 6 }
  const reaches = (Object.keys(TIMES) as Often[]).map((value) => ({ value, label: t.offering[value] }))

  const ask = (set?: Offering) => void asking.run(async () => (offering = await app.ask({ type: 'offering', set })))
  onMount(() => ask())
</script>

{#if offering}
  <SettingsCard group="oferecer">
    {#snippet action()}
      <Switch aria-label={t.offering.title} bind:checked={() => offering!.on, (on) => ask({ ...offering!, on })} />
    {/snippet}
    {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
    <Segmented label={t.offering.reach} fill options={reaches} bind:value={() => offering!.reach, (reach) => ask({ ...offering!, reach })} />
    <p class="text-13 text-muted">{t.offering.howMany(TIMES[offering.reach])}</p>
    {#if offering.halved}<p class="text-13 text-muted">{t.offering.halved}</p>{/if}
  </SettingsCard>
{/if}
