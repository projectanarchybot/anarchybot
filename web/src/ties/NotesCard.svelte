<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { t } from '../lib/page-texts'
  import type { NotesFolder } from '../lib/protocol'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Field from '../ui/Field.svelte'
  import ItemRow from '../settings/ItemRow.svelte'
  import SettingsCard from '../settings/SettingsCard.svelte'

  /** The folder of Markdown notes the bots of the owner read where it is. */
  const app = useApp()
  const asking = new Asking()
  const words = $derived(t.ties.notes)

  let notes = $state.raw<NotesFolder>()
  /** A path being written, when none of the found ones is the one. */
  let other = $state<string>()

  void asking.run(async () => (notes = await app.ask({ type: 'notesFolder' })))

  const use = (folder: string | undefined) =>
    asking.run(async () => {
      notes = await app.ask({ type: 'setNotesFolder', folder })
      other = undefined
    })

  function send(event: SubmitEvent) {
    event.preventDefault()
    if (other?.trim()) void use(other.trim())
  }
</script>

<SettingsCard group="notas">
  {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
  {#if notes?.folder}
    <ul>
      <ItemRow title={notes.folder} detail={notes.readable ? words.count(notes.notes) : words.unreadable} wrong={!notes.readable} wrap>
        {#snippet end()}
          <Button class="h-9 px-3.5 max-mid:h-11" disabled={asking.busy} onclick={() => void use(undefined)}>{words.remove}</Button>
        {/snippet}
      </ItemRow>
    </ul>
  {:else if notes}
    <p class="text-13 text-muted">{words.help}</p>
    {#if notes.found.length > 0}
      <h3 class="text-13 font-semibold">{words.found}</h3>
      <ul class="flex flex-col gap-2">
        {#each notes.found as folder (folder)}
          <ItemRow title={folder.split(/[/\\]/).at(-1) ?? folder} detail={folder} wrap>
            {#snippet end()}
              <Button class="h-9 px-3.5 max-mid:h-11" aria-label={`${words.use}: ${folder}`} disabled={asking.busy} onclick={() => void use(folder)}>{words.use}</Button>
            {/snippet}
          </ItemRow>
        {/each}
      </ul>
    {/if}
    {#if other === undefined}
      <Button look="quiet" class="h-9 self-start px-3 max-mid:h-11" onclick={() => (other = '')}>{words.other}</Button>
    {:else}
      <form class="flex flex-col gap-2" onsubmit={send}>
        <Field label={words.other} help={words.otherHelp}>
          {#snippet children(field)}
            <input class="control h-12 max-mid:text-16" autocomplete="off" spellcheck="false" required {...field} bind:value={other} />
          {/snippet}
        </Field>
        <Button type="submit" class="h-9 self-start px-3.5 max-mid:h-11" disabled={asking.busy}>{words.use}</Button>
      </form>
    {/if}
  {/if}
</SettingsCard>
