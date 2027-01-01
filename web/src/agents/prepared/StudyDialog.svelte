<script lang="ts">
  import { useApp } from '../../lib/app.svelte'
  import type { AskedOfBot } from './asked'
  import { Asking } from '../../lib/asking.svelte'
  import { t } from '../../lib/page-texts'
  import type { Learnt } from '../../lib/protocol'
  import FileRow from '../../mail/FileRow.svelte'
  import Alert from '../../ui/Alert.svelte'
  import Dialog from '../../ui/Dialog.svelte'
  import Field from '../../ui/Field.svelte'
  import FileField from '../../ui/FileField.svelte'
  import IconButton from '../../ui/IconButton.svelte'

  /** What the person gives the bot to read before it begins, and what it learned of it. */
  let { agentId, name, projectId, onclose }: AskedOfBot = $props()

  const app = useApp()
  const asking = new Asking()
  /** As many as the server reads, and no more of a file than it takes. */
  const MOST = 5
  const LONGEST = 20_000

  let pages = $state('')
  let files = $state.raw<File[]>([])
  let learnt = $state.raw<Learnt>()

  async function read() {
    const addresses = pages.split('\n').map((line) => line.trim())
    const given = addresses.filter((line) => line !== '').slice(0, MOST)
    if (given.length === 0 && files.length === 0) return
    await asking.run(async () => {
      const texts = await Promise.all(files.map(async (file) => ({ name: file.name, text: (await file.text()).slice(0, LONGEST) })))
      learnt = await app.ask({ type: 'studyBot', agentId, projectId, given: { pages: given, files: texts } })
    })
  }
</script>

<Dialog
  title={t.prepared.studyTitle(name)}
  submitLabel={learnt ? undefined : asking.busy ? t.prepared.reading : t.prepared.read}
  cancelLabel={learnt ? t.close : undefined}
  busy={asking.busy}
  dimmed
  {onclose}
  onsubmit={() => void read()}
>
  <div class="flex flex-col gap-4">
    {#if learnt}
      <div class="flex flex-col gap-2" role="status">
        {#if learnt.sentences.length > 0}
          <h3 class="font-medium">{t.prepared.learned}</h3>
          <ul class="flex list-disc flex-col gap-1 pl-5">
            {#each learnt.sentences as sentence, at (at)}<li class="[overflow-wrap:anywhere]">{sentence}</li>{/each}
          </ul>
          <p class="text-13 text-muted">{t.prepared.learnedNote}</p>
        {:else}
          <p>{t.prepared.nothing}</p>
        {/if}
        {#if learnt.unread.length > 0}
          <p class="text-13 text-muted [overflow-wrap:anywhere]">{t.prepared.unread(learnt.unread.join(', '))}</p>
        {/if}
      </div>
    {:else}
      <Field label={t.prepared.pages}>
        {#snippet children(field)}
          <textarea class="control min-h-24 resize-y py-3.5 max-mid:text-16" data-autofocus {...field} bind:value={pages}></textarea>
        {/snippet}
      </Field>
      <div class="flex flex-col gap-2">
        <FileField label={t.prepared.files} accept=".txt,.md,.csv,text/*" multiple onpicked={(file) => (files = [...files, file].slice(0, MOST))} />
        {#if files.length > 0}
          <ul class="flex flex-col gap-2">
            {#each files as file, at (at)}
              <FileRow name={file.name} bytes={file.size}>
                {#snippet end()}
                  <IconButton icon="x" label={t.mailPage.removeFile(file.name)} size={44} onclick={() => (files = files.filter((one) => one !== file))} />
                {/snippet}
              </FileRow>
            {/each}
          </ul>
        {/if}
      </div>
    {/if}
    {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
  </div>
</Dialog>
