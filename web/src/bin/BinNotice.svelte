<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { t } from '../lib/page-texts'
  import { conversationHref } from '../lib/route'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Pill from '../ui/Pill.svelte'

  /** A conversation was just put in the bin: it can come right back from here. */
  let { id }: { id: string } = $props()

  const app = useApp()
  const asking = new Asking()
  /** Long enough to read it and press, as an undo of mail has. */
  const SHOWN_MS = 8000

  $effect(() => {
    // Each removal starts the time over.
    void id
    const gone = setTimeout(() => (app.binned = undefined), SHOWN_MS)
    return () => clearTimeout(gone)
  })

  function undo() {
    void asking.run(async () => {
      await app.ask({ type: 'binBack', id })
      app.binned = undefined
      location.hash = conversationHref(id)
    })
  }
</script>

<div role="status">
  <Pill title={t.bin.notice}>
    {#snippet end()}
      <Button look="outlineDark" class="h-11 px-4" aria-busy={asking.busy} onclick={undo}>{t.bin.undo}</Button>
    {/snippet}
  </Pill>
</div>
{#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
