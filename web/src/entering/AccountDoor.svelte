<script lang="ts">
  import { untrack } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import { t } from '../lib/page-texts'
  import type { Door } from '../lib/protocol'
  import { stand } from '../lib/server'
  import { CODE_DIGITS } from '../lib/session'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import CodeField from '../ui/CodeField.svelte'
  import { CodeEntry } from './code.svelte'
  import EntryCard from './EntryCard.svelte'

  let { door: found }: { door: Door } = $props()

  /** How often it asks whether the person answered. */
  const ASK_MS = 1500

  const app = useApp()
  const entry = new CodeEntry(app)
  let door = $state.raw(untrack(() => found))

  // While it waits, it asks how it stands: the person may answer at any moment.
  $effect(() => {
    if (door.arrival !== 'waiting') return
    const timer = setTimeout(async () => {
      const at = await stand()
      if (at === 'in') app.reconnect()
      // Another object asks again, as what did not answer does.
      door = (typeof at === 'object' && at.door) || { ...door }
    }, ASK_MS)
    return () => clearTimeout(timer)
  })

  /** Where this computer takes it, the person confirms by the e-mail of the account, and no code is typed. */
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
    else if (door.arrival === 'waiting') void entry.submit()
    else location.assign(door.site)
  }}
>
  {#if byEmail}
    <Button look="strong" type="submit" class="h-13 text-16">{t.door.byEmail}</Button>
  {:else if door.arrival === 'waiting'}
    <CodeField bind:code={entry.code} label={t.door.code} />
    {#if entry.problem}<Alert>{entry.problem}</Alert>{/if}
    <Button look="strong" type="submit" class="h-13 text-16" disabled={entry.code.length < CODE_DIGITS || entry.wait > 0} aria-busy={entry.busy}>
      {t.enter.button}
    </Button>
  {:else}
    <Button look="strong" type="submit" class="h-13 text-16">{t.door.site}</Button>
  {/if}
</EntryCard>
