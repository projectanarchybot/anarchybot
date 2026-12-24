<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { t } from '../lib/page-texts'
  import { readLetters, readTheme, watchLook, wear } from '../lib/preferences'
  import type { Appearance, Look } from '../lib/protocol'
  import Alert from '../ui/Alert.svelte'
  import ChangeRow from '../conversation/ChangeRow.svelte'
  import { labelOf, lookOf, valueOf } from '../conversation/adjusted'
  import { offersFor, type Offer } from './offers'

  let { typed }: { typed: string } = $props()

  const app = useApp()
  const asking = new Asking()
  let look = $state<Pick<Look, 'theme' | 'letters'>>({ theme: readTheme(), letters: readLetters() })
  $effect(() => watchLook((now) => (look = now)))

  /** What was changed from here, kept in place to be given back. */
  let made = $state<(Offer & { undone?: boolean })[]>([])

  const rows = $derived([
    ...made,
    ...offersFor(typed, look, app.advanced).filter((offer) => !made.some((one) => one.setting === offer.setting)),
  ])

  async function set(setting: Offer['setting'], value: string): Promise<boolean> {
    if (setting !== 'mode') {
      wear({ setting, value } as Appearance)
      return true
    }
    return asking.run(() => app.ask({ type: 'setMode', advanced: value === 'complete' }))
  }

  async function change(offer: Offer) {
    if (await set(offer.setting, offer.after)) made.push({ ...offer })
  }

  async function undo(one: (typeof made)[number]) {
    if (await set(one.setting, one.before)) one.undone = true
  }

  function endOf(row: (typeof rows)[number]) {
    const kept = made.find((one) => one.setting === row.setting)
    if (!kept) return { label: t.adjust.verbs.change, strong: true, press: () => void change(row) }
    return kept.undone ? undefined : { label: t.adjust.undo, press: () => void undo(kept) }
  }

  function detailOf(row: (typeof rows)[number]): string {
    const kept = made.find((one) => one.setting === row.setting)
    if (!kept) return t.adjust.isNow(valueOf(row.setting, row.before))
    return kept.undone ? t.adjust.undone : t.adjust.was(valueOf(row.setting, row.before))
  }
</script>

{#each rows as row (`${row.setting}:${row.after}`)}
  <ChangeRow look={lookOf(row.setting)} title="{labelOf(row.setting)}: {valueOf(row.setting, row.after)}" detail={detailOf(row)} end={endOf(row)} />
{/each}
{#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
