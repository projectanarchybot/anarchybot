<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { now } from '../lib/clock.svelte'
  import { latest } from '../lib/latest.svelte'
  import { capitalized } from '../lib/page-format'
  import { t } from '../lib/page-texts'
  import type { Automation, AutomationRun, RunBack, RunEntry } from '../lib/protocol'
  import { conversationHref } from '../lib/route'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import TitledModal from '../ui/TitledModal.svelte'
  import UndoDialog from './UndoDialog.svelte'
  import { didWhat, moment, reasonOf } from './words'

  type Props = { automation: Automation; engine: string; onclose: () => void }
  let { automation, engine, onclose }: Props = $props()

  const app = useApp()
  const words = $derived(t.automations)

  const asked = latest(() => {
    // Asked again whenever one runs or is taken back.
    void app.workspace?.automationsRev
    return () => app.ask({ type: 'automationRuns', id: automation.id })
  })
  const done = $derived(new Map(asked.value?.map((run) => [run.seq, run])))

  /** The run being asked about before it is taken back. */
  let undoing = $state.raw<{ run: AutomationRun; back: RunBack }>()
  /** What was meant to come back and did not. */
  let stayed = $state.raw<RunEntry[]>([])

  const comesBack = ({ back }: RunEntry) => back === 'undo' || back === 'forget'
  const undoable = (back: RunBack | undefined): back is RunBack => back !== undefined && back.undoneAt === undefined && back.entries.some(comesBack)

  /** What a run is called in its line: what it did, or else how it went. */
  function named(run: AutomationRun, back: RunBack | undefined): string {
    if (run.undoneAt !== undefined || back?.undoneAt !== undefined) return words.undone
    const first = back?.entries[0]
    return first ? didWhat(first) : words.states[run.state]
  }

  /** When it was, followed by how it went where its name does not say so. */
  function when(run: AutomationRun, back: RunBack | undefined): string {
    const at = capitalized(moment(run.at, now()))
    return run.state === 'done' || named(run, back) === words.states[run.state] ? at : `${at}: ${words.states[run.state]}`
  }
</script>

<TitledModal title={automation.name} about={words.latest} icon={{ name: 'zap', color: 'orange' }} {onclose}>
  {#if asked.failure}<Alert>{asked.failure}</Alert>{/if}
  {#each stayed as entry (entry.id)}<Alert>{words.notUndone(entry.title)}</Alert>{/each}
  <ul class="flex flex-col">
    {#each automation.runs as run (run.seq)}
      {const back = $derived(done.get(run.seq))}
      <li class="flex min-h-14 items-center gap-2.5 text-14">
        <span class="flex min-w-0 flex-1 flex-col">
          <span class="truncate font-medium">{named(run, back)}</span>
          <span class="text-13 text-muted">{when(run, back)}</span>
          {#if run.state === 'failed'}<span class="text-13 text-muted">{reasonOf(run, engine)}</span>{/if}
        </span>
        {#if run.conversationId}
          <a class="flex h-11 flex-none items-center font-medium text-blue-ink underline" href={conversationHref(run.conversationId)}>{words.open}</a>
        {/if}
        {#if app.participates && run.undoneAt === undefined && undoable(back)}
          <Button look="quiet" class="h-11 px-3" onclick={() => (undoing = { run, back })}>{t.deeds.undo}</Button>
        {/if}
      </li>
    {/each}
  </ul>
</TitledModal>

{#if undoing}
  <UndoDialog
    automationId={automation.id}
    run={undoing.back}
    at={undoing.run.at}
    onclose={() => (undoing = undefined)}
    ondone={(left) => {
      const expected = new Set(undoing?.back.entries.filter(comesBack).map((entry) => entry.id))
      stayed = left.filter((entry) => expected.has(entry.id))
      undoing = undefined
    }}
  />
{/if}
