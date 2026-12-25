<script lang="ts">
  import { parse } from '../lib/markdown-blocks'
  import { t } from '../lib/page-texts'
  import { tableOf } from '../lib/table'
  import Alert from '../ui/Alert.svelte'
  import DialogHeader from '../ui/DialogHeader.svelte'
  import Markdown from '../ui/Markdown.svelte'
  import Modal from '../ui/Modal.svelte'
  import Spinner from '../ui/Spinner.svelte'

  /** `url` is where the bytes of the file are. */
  type Props = { name: string; url: string; title: string; onclose: () => void }
  let { name, url, title, onclose }: Props = $props()

  const titleId = $props.id()

  /** The lines of a sheet that are drawn: the rest is in the file. */
  const ROWS = 500

  async function blocks(of: string, at: string) {
    // Of a file that is not text, the server keeps a reading beside it.
    const reading = /\.(docx|xlsx|pdf)$/i.test(of) ? `${at.includes('?') ? '&' : '?'}read=1` : ''
    const answer = await fetch(`${at}${reading}`)
    if (!answer.ok) throw new Error(String(answer.status))
    const written = await answer.text()
    return parse(of.endsWith('.csv') ? tableOf(written.split('\n', ROWS).join('\n')) : written)
  }

  const read = $derived(blocks(name, url))
</script>

<!-- A file, read without leaving where one is. -->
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
