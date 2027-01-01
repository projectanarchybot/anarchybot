<script lang="ts">
  import { narrow, useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { now } from '../lib/clock.svelte'
  import { writtenAt } from '../lib/page-format'
  import { latest } from '../lib/latest.svelte'
  import type { Note } from '../lib/protocol'
  import { MEMORY } from '../lib/route'
  import { t } from '../lib/page-texts'
  import Bot from '../ui/Bot.svelte'
  import Alert from '../ui/Alert.svelte'
  import Confirm from '../ui/Confirm.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import WhoWaits from './WhoWaits.svelte'

  type Props = { agentId: string; revision: string }
  let { agentId, revision }: Props = $props()

  const app = useApp()
  const removing = new Asking()
  const agent = $derived(app.agent(agentId))

  const notes = latest(() => {
    const of = agentId
    void revision
    return () => app.ask({ type: 'memoryNotes', agentId: of })
  })
  let doomed = $state.raw<Note>()

  /** Enough to know which one, short enough for the question to fit the screen. */
  const excerpt = (text: string) => (text.length > 160 ? `${text.slice(0, 160)}…` : text)

  function remove(note: Note) {
    doomed = undefined
    void removing.inTurn(note.id, () => app.ask({ type: 'removeMemoryNote', id: note.id }))
  }
</script>

<main class="flex min-h-0 min-w-0 flex-1 flex-col gap-4 overflow-y-auto p-6 max-mid:px-4 max-mid:py-2 mid:rounded-[24px] mid:surface">
  <header class="flex flex-none items-center gap-3">
    {#if narrow.current}<IconButton icon="chevronLeft" label={t.back} size={44} iconSize={22} href={MEMORY} />{/if}
    <Bot {agent} />
    <h1 class="text-22 font-semibold">{t.memoryPage.notesFrom(agent.name)}</h1>
  </header>
  {#if notes.failure}<Alert>{notes.failure}</Alert>{/if}
  {#if removing.failure}<Alert>{removing.failure}</Alert>{/if}
  <WhoWaits {agentId} {revision} />
  {#if notes.value?.length === 0}<p class="text-muted">{t.memoryPage.noNotes}</p>{/if}
  <ul class="flex flex-col gap-2">
    {#each notes.value ?? [] as note (note.id)}
      <li class="flex flex-none items-start gap-3 rounded-2xl bg-field py-3 pr-2 pl-4">
        <span class="flex min-w-0 flex-1 flex-col gap-1">
          <span class="whitespace-pre-wrap [overflow-wrap:anywhere]">{note.text}</span>
          <span class="text-13 text-muted">{writtenAt(note.at, now(), false)}</span>
        </span>
        {#if app.participates}<IconButton icon="trash" label={t.memoryPage.removeNote} onclick={() => (doomed = note)} />{/if}
      </li>
    {/each}
  </ul>
</main>

{#if doomed}
  {const note = $derived(doomed)}
  <Confirm
    icon="trash"
    title={t.memoryPage.removeNoteTitle}
    text={excerpt(note.text)}
    confirmLabel={t.remove}
    onconfirm={() => remove(note)}
    oncancel={() => (doomed = undefined)}
  />
{/if}
