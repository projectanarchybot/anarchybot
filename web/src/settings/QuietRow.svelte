<script lang="ts">
  import { onMount } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { t } from '../lib/page-texts'
  import type { Quiet } from '../lib/protocol'
  import Alert from '../ui/Alert.svelte'
  import Switch from '../ui/Switch.svelte'
  import ItemRow from './ItemRow.svelte'

  /** The hours in which the bots wait with what they have to say. */
  const app = useApp()
  const asking = new Asking()
  let quiet = $state.raw<Quiet | null>(null)

  /** What is proposed when it is turned on: a night, every day, where the browser is. */
  const night = (): Quiet => ({
    from: '22:00',
    to: '07:00',
    zone: Intl.DateTimeFormat().resolvedOptions().timeZone,
    days: [1, 2, 3, 4, 5, 6, 7],
  })

  const ask = (set?: Quiet) => void asking.run(async () => (quiet = await app.ask({ type: 'quiet', set })))
  onMount(() => ask())

  // No day at all is how the server is told that there are none.
  const turn = (on: boolean) => ask(on ? night() : { ...(quiet ?? night()), days: [] })

  function hour(field: 'from' | 'to', value: string) {
    if (quiet && value) ask({ ...quiet, [field]: value })
  }
</script>

<ItemRow title={t.offering.quiet} detail={quiet ? t.offering.quietDetail(quiet.from, quiet.to) : t.offering.quietOff}>
  {#snippet end()}
    <Switch aria-label={t.offering.quiet} bind:checked={() => quiet !== null, turn} />
  {/snippet}
</ItemRow>
{#if quiet}
  <li class="flex gap-2">
    {#each [['from', t.offering.quietFrom], ['to', t.offering.quietTo]] as const as [field, label] (field)}
      <input type="time" class="control h-11 min-w-0 flex-1 max-mid:text-16" aria-label={label} value={quiet[field]} onchange={(event) => hour(field, event.currentTarget.value)} />
    {/each}
  </li>
{/if}
{#if asking.failure}<li><Alert>{asking.failure}</Alert></li>{/if}
