<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { t } from '../lib/page-texts'
  import type { Block, BlockBody, LivePage } from '../lib/protocol'
  import IconButton from '../ui/IconButton.svelte'
  import Modal from '../ui/Modal.svelte'
  import { askBot } from './ask'
  import { withUnit } from './values'

  type Props = { page: LivePage; block: Block; onclose: () => void }
  let { page, block, onclose }: Props = $props()

  const app = useApp()
  const titleId = $props.id()
  let words = $state('')

  /** The piece that is going to change, told in two lines. */
  function told(body: BlockBody): [string, string] {
    switch (body.kind) {
      case 'text':
        return [body.title ?? '', body.text]
      case 'table':
        return [body.title ?? body.columns.join(', '), body.rows.map((row) => row.join(', ')).join('; ')]
      case 'chart':
        return [body.title, body.points.map(([name, value]) => `${name} ${withUnit(value, body.unit)}`).join(', ')]
      case 'numbers':
        return [body.items.map((item) => item.label).join(', '), body.items.map((item) => item.value).join(', ')]
      case 'checklist':
        return [body.title ?? '', body.items.map((item) => item.text).join(', ')]
      case 'button':
        return [body.label, body.does]
      case 'image':
        return ['', body.alt]
      case 'alert':
        return [body.title, body.text]
      case 'dates':
        return [body.title, body.items.map((item) => item.title).join(', ')]
      case 'progress':
        return [body.title, body.items.map((item) => `${item.label} ${t.teams.of(item.done, item.of)}`).join(', ')]
    }
  }
  const [title, detail] = $derived(told(block.body))

  function send(event: SubmitEvent) {
    event.preventDefault()
    if (words.trim() === '') return
    askBot(app, page, t.livePages.changeSaid(words.trim(), page.title, page.id, block.id))
    onclose()
  }
</script>

<!-- One piece is asked to be changed: what it is, what is wanted, and what is kept. -->
<Modal labelledby={titleId} width={420} {onclose}>
  <form class="flex min-h-0 flex-col gap-3 overflow-y-auto p-5" onsubmit={send}>
    <h2 class="sr-only" id={titleId}>{t.livePages.changeHere}</h2>
    <div class="rounded-[18px] border-2 border-blue px-4 py-3">
      {#if title}<p class="font-semibold break-words">{title}</p>{/if}
      <p class="line-clamp-2 break-words text-muted">{detail}</p>
    </div>
    <div class="flex h-15 items-center gap-2 rounded-full border-2 border-blue pr-2 pl-5">
      <!-- svelte-ignore a11y_autofocus -->
      <input class="min-w-0 flex-1 bg-transparent text-ink outline-none placeholder:text-muted max-mid:text-16" aria-label={t.livePages.changeField} placeholder={t.livePages.changeField} maxlength="500" autofocus bind:value={words} />
      <IconButton icon="arrowUp" label={t.livePages.changeSend} look="strong" size={44} type="submit" disabled={words.trim() === ''} />
    </div>
    <p class="text-13 text-muted">{t.livePages.changeNote(app.agent(page.agentId).name)}</p>
  </form>
</Modal>
