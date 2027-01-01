<script lang="ts">
  import { onMount } from 'svelte'
  import SaveDialog from '../inside/SaveDialog.svelte'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { t } from '../lib/page-texts'
  import type { Quiet } from '../lib/protocol'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Switch from '../ui/Switch.svelte'
  import SettingsCard from './SettingsCard.svelte'

  /** The hours in which the bots wait with what they have to say. `toggle` is absent where they are only changed. */
  let { toggle = true }: { toggle?: boolean } = $props()

  const app = useApp()
  const asking = new Asking()
  let quiet = $state.raw<Quiet | null>(null)
  let changing = $state<{ from: string; to: string }>()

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

<SettingsCard group="silencio">
  {#snippet action()}
    <Button class="h-10 flex-none px-4 max-mid:h-11" aria-label={`${t.settingsPage.change}: ${t.offering.quiet}`} onclick={change}>{t.settingsPage.change}</Button>
    {#if toggle}<Switch aria-label={t.offering.quiet} bind:checked={() => quiet !== null, turn} />{/if}
  {/snippet}
  <p class="text-13 text-muted">{quiet ? t.offering.quietDetail(quiet.from, quiet.to) : t.offering.quietOff}</p>
  {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
</SettingsCard>

{#if changing}
  <SaveDialog title={t.offering.quiet} onsave={() => keep({ ...(quiet ?? night()), ...changing })} onclose={() => (changing = undefined)}>
    <div class="flex gap-2">
      {#each [['from', t.offering.quietFrom], ['to', t.offering.quietTo]] as const as [field, label] (field)}
        <input type="time" class="control h-11 min-w-0 flex-1 max-mid:text-16" aria-label={label} required bind:value={changing[field]} />
      {/each}
    </div>
  </SaveDialog>
{/if}
