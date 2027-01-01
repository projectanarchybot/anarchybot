<script lang="ts">
  import { untrack } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import { t } from '../lib/page-texts'
  import type { AccountStanding } from '../lib/protocol'
  import { stand } from '../lib/server'
  import Button from '../ui/Button.svelte'
  import EntryCard from './EntryCard.svelte'

  let { door: found }: { door: AccountStanding } = $props()

  /** How often it asks whether the person answered. */
  const ASK_MS = 1500

  const app = useApp()
  let door = $state.raw(untrack(() => found))

  // While it waits, it asks how it stands: the person may answer at any moment.
  $effect(() => {
    if (door.arrival !== 'waiting') return
    const timer = setTimeout(async () => {
      const at = await stand()
      if (at === 'in') app.reconnect()
      // Another object asks again, as what did not answer does.
      door = typeof at === 'object' && at.door?.door === 'account' ? at.door : { ...door }
    }, ASK_MS)
    return () => clearTimeout(timer)
  })

  /** Where this computer takes it, the person confirms by the e-mail of the account. */
  const byEmail = $derived(door.arrival === 'waiting' ? door.sure : undefined)

  const words = $derived(
    door.arrival === 'waiting' ? { title: t.door.title, ask: t.door.ask(door.computer) } : t.door[door.arrival],
  )
</script>

<!-- Who came through the account and is not let in yet. -->
<EntryCard
  title={words.title}
  ask={words.ask}
  onsubmit={() => {
    // In another page: this one goes on asking how it stands.
    if (byEmail) window.open(byEmail, '_blank', 'noopener')
    else if (door.arrival !== 'waiting') location.assign(door.site)
  }}
>
  {#if byEmail}
    <Button look="strong" type="submit" class="h-13 text-16">{t.door.byEmail}</Button>
  {:else if door.arrival !== 'waiting'}
    <Button look="strong" type="submit" class="h-13 text-16">{t.door.site}</Button>
  {/if}
</EntryCard>
