<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { now } from '../lib/clock.svelte'
  import { duration } from '../lib/format'
  import { t } from '../lib/page-texts'
  import type { Removal } from '../lib/protocol'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Command from '../ui/Command.svelte'
  import Spinner from '../ui/Spinner.svelte'
  import Window from '../ui/Window.svelte'

  /** On every screen of every owner while the server is being removed, with the way to give up. */
  let { removal }: { removal: Removal } = $props()

  const app = useApp()
  const asking = new Asking()
  const words = $derived(t.care.removing)

  const download = () =>
    asking.run(async () => {
      const { address } = await app.ask({ type: 'downloadCopy' })
      location.assign(address)
    })
</script>

<!-- Only giving up leaves it: closing it would lose the way to do so. -->
<Window title={words.going(app.workspace?.serverName ?? 'anarchy')} onclose={() => {}}>
  {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
  <div class="flex flex-col gap-2" role="status">
    {#if removal.erasing}
      <p class="flex items-center gap-2.5"><Spinner />{words.erasing}</p>
    {:else if removal.at !== undefined}
      <p class="tabular-nums">{words.erasesIn(duration(Math.max(0, removal.at - now())))}</p>
    {:else if removal.download}
      <p>{words.take}</p>
    {:else}
      <p class="flex items-center gap-2.5"><Spinner />{words.copying}</p>
    {/if}
    {#if removal.command}
      <p class="text-13 text-muted">{words.command}</p>
      <Command command={removal.command} />
    {:else}
      <p class="text-13 text-muted">{removal.programGoes ? words.programGoes : words.programStays}</p>
    {/if}
  </div>
  {#snippet actions()}
    {#if !removal.erasing}
      <Button look={removal.download ? 'outline' : 'strong'} class="h-11 px-4" aria-busy={asking.busy} onclick={() => void asking.run(() => app.ask({ type: 'giveUpRemoval' }))}>
        {words.giveUp}
      </Button>
      {#if removal.download}
        <Button look="strong" class="h-11 px-4" aria-busy={asking.busy} onclick={() => void download()}>{words.takeIt}</Button>
      {/if}
    {/if}
  {/snippet}
</Window>
