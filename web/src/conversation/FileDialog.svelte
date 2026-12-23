<script lang="ts">
  import { MarkdownStream } from '../lib/markdown'
  import { t } from '../lib/page-texts'
  import type { Attachment } from '../lib/protocol'
  import { tableOf } from '../lib/table'
  import Alert from '../ui/Alert.svelte'
  import DialogHeader from '../ui/DialogHeader.svelte'
  import Markdown from '../ui/Markdown.svelte'
  import Modal from '../ui/Modal.svelte'
  import Spinner from '../ui/Spinner.svelte'

  type Props = { file: Attachment; title: string; onclose: () => void }
  let { file, title, onclose }: Props = $props()

  const titleId = $props.id()

  async function blocks(of: Attachment) {
    const answer = await fetch(`/files/${of.id}`)
    if (!answer.ok) throw new Error(String(answer.status))
    const written = await answer.text()
    const markdown = new MarkdownStream()
    markdown.push(of.name.endsWith('.csv') ? tableOf(written) : written)
    markdown.close()
    return markdown.settled
  }

  const read = $derived(blocks(file))
</script>

<!-- What a bot made, read without leaving the conversation. -->
<Modal labelledby={titleId} width={760} placement="tall" {onclose}>
  <DialogHeader {title} id={titleId} {onclose} />
  <div class="min-h-0 overflow-y-auto px-6 pb-6 max-mid:px-5">
    {#await read}
      <Spinner />
    {:then found}
      <Markdown blocks={found} />
    {:catch}
      <Alert>{t.made.failed}</Alert>
    {/await}
  </div>
</Modal>
