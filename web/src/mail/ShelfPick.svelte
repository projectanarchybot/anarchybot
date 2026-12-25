<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { latest } from '../lib/latest.svelte'
  import { t } from '../lib/page-texts'
  import type { FileEntry } from '../lib/protocol'
  import Alert from '../ui/Alert.svelte'
  import Spinner from '../ui/Spinner.svelte'
  import TitledModal from '../ui/TitledModal.svelte'
  import FileRow from './FileRow.svelte'
  import Button from '../ui/Button.svelte'

  type Props = { onpick: (file: FileEntry) => void; onclose: () => void }
  let { onpick, onclose }: Props = $props()

  const app = useApp()
  const shelf = latest(() => () => app.ask({ type: 'files' }))
</script>

<!-- A file the person already keeps, to go with the e-mail. -->
<TitledModal title={t.mailPage.fromFiles} {onclose}>
  {#if shelf.failure}<Alert>{shelf.failure}</Alert>
  {:else if !shelf.value}<Spinner />
  {:else if shelf.value.files.length === 0}<p class="text-muted">{t.mailPage.noFiles}</p>
  {:else}
    <ul class="flex flex-col gap-2">
      {#each shelf.value.files as file (file.id)}
        <FileRow name={file.name} bytes={file.bytes}>
          {#snippet end()}
            <Button class="h-11 px-4" aria-label={`${t.mailPage.addFile}: ${file.name}`} onclick={() => onpick(file)}>{t.mailPage.addFile}</Button>
          {/snippet}
        </FileRow>
      {/each}
    </ul>
  {/if}
</TitledModal>
