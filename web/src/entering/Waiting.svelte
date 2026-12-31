<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { t } from '../lib/page-texts'
  import { stand } from '../lib/server'
  import Spinner from '../ui/Spinner.svelte'
  import EntryCard from './EntryCard.svelte'

  /** How often it asks whether somebody answered. */
  const EVERY_MS = 4000

  const app = useApp()

  /** A no, or nobody answered in time. */
  let ended = $state(false)

  // Until the yes comes, this page is told nothing but that it waits.
  $effect(() => {
    if (ended) return
    const timer = setInterval(() => {
      void stand().then((at) => {
        if (at === 'in') app.reconnect()
        else ended = typeof at === 'object' && !at.waiting
      })
    }, EVERY_MS)
    return () => clearInterval(timer)
  })
</script>

<EntryCard title={ended ? t.join.ended : t.join.waiting} ask={ended ? t.join.endedNote : t.join.waitingNote} onsubmit={() => undefined}>
  {#if !ended}<Spinner label={t.join.waiting} />{/if}
</EntryCard>
