<script lang="ts">
  import { onMount } from 'svelte'
  import SaveDialog from '../inside/SaveDialog.svelte'
  import { narrow, useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { t } from '../lib/page-texts'
  import type { Quiet } from '../lib/protocol'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Switch from '../ui/Switch.svelte'
  import ItemRow from './ItemRow.svelte'

  /** The hours in which the bots wait with what they have to say. `toggle` is absent where they are only changed. */
  let { toggle = true }: { toggle?: boolean } = $props()

  const app = useApp()
  const asking = new Asking()
  let quiet = $state.raw<Quiet | null>(null)
  let changing = $state<{ from: string; to: string }>()
  // A phone has no room for both: with the switch there, the name of the row changes the hours.
  const tight = $derived(toggle && narrow.current)

  /** What is proposed when it is turned on: a night, every day, where the browser is. */
  const night = (): Quiet => ({
    from: '22:00',
    to: '07:00',
    zone: Intl.DateTimeFormat().resolvedOptions().timeZone,
    days: [1, 2, 3, 4, 5, 6, 7],
  })

  onMount(() => void asking.run(async () => (quiet = await app.ask({ type: 'quiet' }))))

  const keep = async (set: Quiet) => (quiet = await app.ask({ type: 'quiet', set }))
  // No day at all is how the server is told that there are none.
  const turn = (on: boolean) => void asking.run(() => keep(on ? night() : { ...(quiet ?? night()), days: [] }))

  function change() {
    const { from, to } = quiet ?? night()
    changing = { from, to }
  }
</script>

<ItemRow title={t.offering.quiet} detail={quiet ? t.offering.quietDetail(quiet.from, quiet.to) : t.offering.quietOff} wrap wholeTitle onopen={tight ? change : undefined} below={asking.failure ? failed : undefined}>
  {#snippet end()}
    {#if !tight}
      <Button look={toggle ? 'quiet' : 'outline'} class={['h-11 flex-none', toggle ? 'px-2' : 'px-4']} aria-label={`${t.settingsPage.change}: ${t.offering.quiet}`} onclick={change}>
        {t.settingsPage.change}
      </Button>
    {/if}
    {#if toggle}<Switch aria-label={t.offering.quiet} bind:checked={() => quiet !== null, turn} />{/if}
  {/snippet}
</ItemRow>

{#snippet failed()}
  <Alert>{asking.failure}</Alert>
{/snippet}

{#if changing}
  <SaveDialog title={t.offering.quiet} onsave={() => keep({ ...(quiet ?? night()), ...changing })} onclose={() => (changing = undefined)}>
    <div class="flex gap-2">
      {#each [['from', t.offering.quietFrom], ['to', t.offering.quietTo]] as const as [field, label] (field)}
        <input type="time" class="control h-11 min-w-0 flex-1 max-mid:text-16" aria-label={label} required bind:value={changing[field]} />
      {/each}
    </div>
  </SaveDialog>
{/if}
