<script lang="ts">
  import { useApp } from '../../lib/app.svelte'
  import { Asking } from '../../lib/asking.svelte'
  import { shortDay } from '../../lib/page-format'
  import { t } from '../../lib/page-texts'
  import type { FileEntry, BoardPiece, Workspace } from '../../lib/protocol'
  import { BOARD } from '../../lib/route'
  import { tongueOf } from '../../lib/tongue'
  import { understand } from '../../things/understand'
  import Alert from '../../ui/Alert.svelte'
  import Bot from '../../ui/Bot.svelte'
  import Button from '../../ui/Button.svelte'
  import CheckRow from '../../ui/CheckRow.svelte'
  import TitledModal from '../../ui/TitledModal.svelte'
  import { taskBot } from './tasks'

  type Props = { workspace: Workspace; file: FileEntry; pieces: BoardPiece[]; onclose: () => void }
  let { workspace, file, pieces, onclose }: Props = $props()

  const app = useApp()
  const doing = new Asking()

  const LONGEST_TITLE = 120
  const bots = $derived(workspace.agents.filter((agent) => !agent.removed))

  /** The notes as they were when it was asked, each taken until the person leaves it out. */
  // svelte-ignore state_referenced_locally (what others write meanwhile changes nothing here)
  const notes = $state(
    pieces.flatMap((piece) => {
      const title = piece.kind === 'note' ? (piece.text ?? '').trim().replace(/\s+/g, ' ').slice(0, LONGEST_TITLE) : ''
      if (!title) return []
      const said = understand(title, tongueOf(t.language), new Date())
      return [{ id: piece.id, title, day: 'day' in said ? said.day : undefined, taken: true }]
    }),
  )
  let made = $state<number>()
  /** Those already made, so that trying again after a failure does not make them twice. */
  const kept = new Set<string>()

  const chosen = $derived(notes.filter((note) => note.taken))

  async function make() {
    await doing.run(async () => {
      for (const note of chosen) {
        if (kept.has(note.id)) continue
        const bot = taskBot(note.title, bots, file.agentId)
        const item = await app.ask({ type: 'saveItem', item: { kind: 'task', title: note.title, agent: bot?.name, date: note.day, stage: 'todo' } })
        // What has a day waits for it; the rest begins now.
        if (!note.day) await app.ask({ type: 'startItem', id: item.id })
        kept.add(note.id)
      }
      made = kept.size
    })
  }
</script>

<TitledModal title={t.toThings.title} {onclose}>
  {#if made !== undefined}
    <p role="status">{t.toThings.done(made)}</p>
    <a class="self-start font-medium text-blue-ink" href={BOARD}>{t.toThings.see}</a>
  {:else if bots.length === 0}
    <p class="text-muted">{t.toThings.noBot}</p>
  {:else if notes.length === 0}
    <p class="text-muted">{t.toThings.none}</p>
  {:else}
    <p class="text-muted">{t.toThings.lead}</p>
    {#if doing.failure}<Alert>{doing.failure}</Alert>{/if}
    <ul class="flex min-h-0 flex-col gap-1 overflow-y-auto">
      {#each notes as note (note.id)}
        {const bot = $derived(taskBot(note.title, bots, file.agentId)!)}
        <li>
          <CheckRow name={note.title} detail={note.day ? t.toThings.until(bot.name, shortDay(new Date(`${note.day}T12:00`))) : t.toThings.starts(bot.name)} boxLast bind:checked={note.taken}>
            {#snippet start()}<Bot agent={bot} size={36} />{/snippet}
          </CheckRow>
        </li>
      {/each}
    </ul>
    <Button look="strong" class="h-11 self-end px-4.5" disabled={doing.busy || chosen.length === 0} onclick={() => void make()}>{t.toThings.make}</Button>
  {/if}
</TitledModal>
