<script lang="ts">
  import { narrow, touch, useApp } from '../lib/app.svelte'
  import type { ConversationView } from '../lib/conversation.svelte'
  import { MarkdownStream } from '../lib/markdown'
  import type { Block } from '../lib/markdown-blocks'
  import { t } from '../lib/page-texts'
  import { why } from '../lib/refusal'
  import { newId } from '../lib/route'
  import Alert from '../ui/Alert.svelte'
  import Bot from '../ui/Bot.svelte'
  import Button from '../ui/Button.svelte'
  import CopyButton from '../ui/CopyButton.svelte'
  import Dots from '../ui/Dots.svelte'
  import FieldForm from '../ui/FieldForm.svelte'
  import GrabHandle from '../ui/GrabHandle.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import Markdown from '../ui/Markdown.svelte'
  import MessageField from '../ui/MessageField.svelte'
  import Modal from '../ui/Modal.svelte'
  import Talk from '../voice/Talk.svelte'

  /** Questions about the conversation that do not go into it, gone when this closes. */
  let { conversation, onclose }: { conversation: ConversationView; onclose: () => void } = $props()

  type Asked = { id: string; question: string; agentId: string; said?: string; blocks?: Block[]; failed?: string; kept?: boolean }

  const app = useApp()
  const titleId = $props.id()
  let asked = $state<Asked[]>([])
  let draft = $state('')
  let field = $state<HTMLTextAreaElement>()

  // The one that answered last, among those still here: the server chooses the same way.
  const agentId = $derived(
    conversation.messages.findLast((message) => message.agentId !== undefined && conversation.agentIds.includes(message.agentId))?.agentId ?? conversation.agentIds[0]!,
  )
  const name = $derived(app.agent(agentId).name)

  function blocksOf(text: string): Block[] {
    const markdown = new MarkdownStream()
    markdown.push(text)
    markdown.close()
    return [...markdown.settled, ...markdown.tail]
  }

  function send() {
    const question = draft.trim()
    if (question === '') return
    draft = ''
    const id = newId()
    const one: Asked = $state({ id, question, agentId })
    asked.push(one)
    app.ask({ type: 'askApart', id, conversationId: conversation.id, text: question }).then(
      (told) => Object.assign(one, { agentId: told.agentId, said: told.text, blocks: blocksOf(told.text) }),
      (error: unknown) => (one.failed = why(error)),
    )
    if (!touch.current) field?.focus()
  }

  function keep(one: Asked) {
    one.kept = true
    app.ask({ type: 'keepApart', id: one.id }).catch((error: unknown) => {
      one.kept = false
      one.failed = why(error)
    })
  }

  function write(said: string) {
    draft = draft === '' ? said : `${draft.trimEnd()} ${said}`
  }
</script>

<Modal labelledby={titleId} width={420} placement="tall" {onclose}>
  {#if narrow.current}<GrabHandle />{/if}
  <header class="flex flex-none items-start gap-3 px-5.5 pt-4.5 pb-2.5">
    <div class="min-w-0 flex-1">
      <h2 class="text-16 font-semibold max-mid:text-20" id={titleId}>{t.conversationMenu.apart}</h2>
      <p class="text-13 text-muted">{t.inside.apartNote(name)}</p>
    </div>
    {#if !narrow.current}<IconButton icon="x" label={t.close} iconSize={18} onclick={onclose} />{/if}
  </header>
  <div class="flex min-h-0 flex-1 flex-col gap-3 overflow-y-auto px-5.5 pb-2" role="log">
    {#each asked as one (one.id)}
      {const agent = $derived(app.agent(one.agentId))}
      <p class="max-w-[84%] flex-none self-end rounded-[22px] rounded-br-lg bg-field px-4 py-2.75 text-15 whitespace-pre-wrap [overflow-wrap:anywhere] max-mid:bg-strong max-mid:text-16 max-mid:text-on-strong">{one.question}</p>
      <!-- On a computer the face stands beside what was answered; on a phone, above it, with the name. -->
      <div class="flex flex-none items-start gap-2.5 max-mid:flex-col max-mid:items-stretch max-mid:gap-3">
        <div class="flex items-center gap-2">
          <Bot {agent} size={32} state={one.said === undefined && !one.failed ? 'thinking' : undefined} />
          <span class="font-semibold mid:sr-only">{agent.name}</span>
          {#if one.said !== undefined}<span class="text-13 text-muted mid:hidden">{t.inside.justNow}</span>{/if}
        </div>
        {#if one.blocks}
          <div class="min-w-0 flex-1 text-15 max-mid:text-16"><Markdown blocks={one.blocks} /></div>
        {:else if !one.failed}
          <span class="flex self-center text-muted max-mid:self-start" role="status" aria-label={t.inside.answering(agent.name)}><Dots size={6} /></span>
        {/if}
      </div>
      {#if one.blocks}
        <div class="flex flex-none items-center gap-1">
          <Button class="h-11 px-4" onclick={() => keep(one)} inert={one.kept}>{one.kept ? t.inside.kept : t.inside.keep}</Button>
          <CopyButton text={one.said!} label={t.conversing.copy} spelled />
        </div>
      {/if}
      {#if one.failed}<Alert>{one.failed}</Alert>{/if}
    {/each}
  </div>
  <div class="flex-none p-3">
    <Talk ondictate={write} value={draft} onvalue={(value) => (draft = value)}>
      {#snippet children(end, talking)}
        <FieldForm hidden={talking} onsend={send}>
          <MessageField class="my-[11px] ml-3 max-h-40 min-h-[22px] min-w-0 flex-1 text-16" rows={1} aria-label={t.inside.apartAsk} placeholder={t.inside.apartAsk} data-autofocus bind:value={draft} bind:element={field} onsend={send} />
          {@render end(draft.trim() === '')}
        </FieldForm>
      {/snippet}
    </Talk>
  </div>
</Modal>
