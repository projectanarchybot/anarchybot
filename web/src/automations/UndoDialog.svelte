<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { now } from '../lib/clock.svelte'
  import { t } from '../lib/page-texts'
  import type { RunBack, RunEntry } from '../lib/protocol'
  import { lookOf, type ScreenKind } from '../things/kinds'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Icon from '../ui/Icon.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import { more } from '../ui/moreIcons'
  import TitledModal from '../ui/TitledModal.svelte'
  import { didWhat, goesBack, moment } from './words'

  type Props = {
    automationId: string
    run: RunBack
    at: number
    onclose: () => void
    /** What stayed. */
    ondone: (left: RunEntry[]) => void
  }
  let { automationId, run, at, onclose, ondone }: Props = $props()

  const app = useApp()
  const asking = new Asking()
  const words = $derived(t.automations)

  type Look = Pick<ScreenKind, 'icon' | 'tone'>

  /** How what is no thing is drawn, by what was done. */
  const LOOKS: Record<string, Look> = {
    eventAdded: { icon: 'calendar', tone: 'violet' },
    eventChanged: { icon: 'calendar', tone: 'violet' },
    eventRemoved: { icon: 'calendar', tone: 'violet' },
    sorted: { icon: 'mail', tone: 'blue' },
    adjusted: { icon: 'settings', tone: 'field' },
    learned: { icon: 'sparkle', tone: 'yellow' },
  }

  const goes = $derived(run.entries.filter((entry) => entry.back === 'undo' || entry.back === 'forget'))
  const stays = $derived(run.entries.filter((entry) => entry.back === 'never' || entry.back === 'changed'))

  function looks({ itemKind, kind }: RunEntry): Look {
    if (itemKind === undefined) return LOOKS[kind] ?? lookOf(kind)
    return itemKind === 'task' ? { icon: 'listChecks', tone: 'blue' } : lookOf(itemKind)
  }

  /** Where a thing is kept. */
  function heldIn({ itemKind, list }: RunEntry): string | undefined {
    return words.heldIn[itemKind ?? ''] ?? (list === undefined ? undefined : words.inList(list))
  }

  function stayed(entry: RunEntry): string {
    if (entry.back === 'changed') return words.changedStays(entry.title)
    return entry.kind === 'sent' ? words.sentStays(entry.title) : words.stays(didWhat(entry))
  }

  function undo() {
    void asking.run(async () => ondone(await app.ask({ type: 'undoRun', id: automationId, run: run.seq })))
  }
</script>

<TitledModal title={words.undoTitle(moment(at, now()))} {onclose}>
  {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
  <ul class="flex flex-col gap-2.5">
    {#each goes as entry (entry.id)}
      {const where = $derived(heldIn(entry))}
      <li class="flex min-h-14 items-center gap-3 rounded-[16px] bg-field px-4 py-2.5 text-14">
        <IconTile {...looks(entry)} size={28} />
        <span class="flex min-w-0 flex-1 flex-col">
          <span class="font-semibold">{goesBack(entry)}</span>
          {#if where}<span class="text-13 text-muted">{where}</span>{/if}
        </span>
      </li>
    {/each}
  </ul>
  {#each stays as entry (entry.id)}
    <p class="flex items-center gap-2 text-13 text-muted">
      <Icon name={entry.kind === 'sent' ? 'mail' : more.warning} size={16} />{stayed(entry)}
    </p>
  {/each}
  <div class="flex justify-end gap-2 pt-3">
    <Button look="quiet" class="h-11 px-4.5" data-autofocus onclick={onclose}>{t.cancel}</Button>
    <Button look="strong" class="h-11 px-4.5" aria-busy={asking.busy} onclick={undo}>{t.deeds.undo}</Button>
  </div>
</TitledModal>
