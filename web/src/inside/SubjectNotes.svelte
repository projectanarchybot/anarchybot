<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { latest } from '../lib/latest.svelte'
  import { t } from '../lib/page-texts'
  import Alert from '../ui/Alert.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import { more } from '../ui/moreIcons'
  import TextDialog from '../ui/TextDialog.svelte'

  /** The notes of the subject of a conversation, a line each. Nothing is drawn where none are kept. */
  let { conversationId }: { conversationId: string } = $props()

  const app = useApp()
  const saving = new Asking()
  /** As the person left them here, until the server is asked again. */
  let written = $state<string>()
  let changing = $state(false)

  const noted = latest(() => {
    void (app.current?.id === conversationId && app.current.noted)
    const question = { type: 'subjectNotes', conversationId } as const
    return async () => {
      const notes = await app.ask(question)
      written = undefined
      return notes
    }
  })
  const notes = $derived(written ?? noted.value)
  const lines = $derived(notes?.split('\n').filter((line) => line.trim() !== '') ?? [])

  async function save(text: string) {
    const kept = await saving.run(() => app.ask({ type: 'putSubjectNotes', conversationId, text }))
    if (!kept) return
    written = text
    changing = false
  }
</script>

{#if notes !== undefined}
  <section class="flex flex-none flex-col gap-2 rounded-[22px] bg-field p-3.5 mid:rounded-[18px]" aria-label={t.notes.title}>
    <header class="flex items-center gap-3">
      <IconTile icon={more.notebookPen} tone="yellow" size={28} />
      <h3 class="min-w-0 flex-1 font-semibold">{t.notes.title}</h3>
      {#if app.participates}
        <IconButton icon="pencil" label={t.notes.change} size={32} iconSize={16} onclick={() => (changing = true)} />
      {/if}
    </header>
    {#if lines.length > 0}
      <ul class="list-disc pl-5 text-14">
        {#each lines as line, at (at)}
          <li class="[overflow-wrap:anywhere]">{line}</li>
        {/each}
      </ul>
    {/if}
    <p class="text-13 text-muted">{t.notes.shared}</p>
  </section>
{/if}

{#if changing}
  <TextDialog title={t.notes.title} label={t.notes.field} about={t.notes.field} text={notes ?? ''} mayEmpty onclose={() => (changing = false)} onsave={(text) => void save(text)}>
    {#if saving.failure}<Alert>{saving.failure}</Alert>{/if}
  </TextDialog>
{/if}
