<script lang="ts">
  import { untrack } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import type { ConversationView } from '../lib/conversation.svelte'
  import { rest } from '../lib/kept'
  import { t } from '../lib/page-texts'
  import Button from '../ui/Button.svelte'
  import { put, writes } from './writes'

  /** `add` is absent where nothing can be attached. */
  type Props = { conversation: ConversationView; field: HTMLTextAreaElement | undefined; add?: (files: File[]) => void }
  let { conversation, field, add }: Props = $props()

  const app = useApp()

  /** The text last made into a file, while it can still be text again. */
  let made = $state.raw<{ of: ConversationView; name: string; text: string }>()
  const kept = $derived(made?.of === conversation ? made : undefined)
  const file = $derived(kept && conversation.attachments.find((one) => one.name === kept.name))
  /** On its way, or refused: the text is not lost then either. */
  const upload = $derived(kept && conversation.uploads.find((one) => one.name === kept.name))

  function unused(): string {
    const taken = new Set([...conversation.attachments, ...conversation.uploads].map((one) => one.name))
    let name = `${t.paste.name}.txt`
    for (let next = 2; taken.has(name); next++) name = `${t.paste.name}-${next}.txt`
    return name
  }

  function makeFile(text: string) {
    const name = unused()
    made = { of: conversation, name, text }
    add?.([new File([text], name, { type: 'text/plain' })])
  }

  // What is being written is kept on this device once the field rests. Only a change is written:
  // showing a conversation never writes over what another tab kept of it.
  $effect(() => {
    const view = conversation
    if (view.title === '') return
    let before = untrack(() => view.draft)
    $effect(() => {
      if (view.draft === before) return
      before = view.draft
      rest(view, app.person)
    })
  })

  $effect(() => {
    if (field) return writes(field, add && makeFile)
  })

  function back() {
    if (!kept || !field) return
    if (file) app.removeAttachment(conversation, file.id)
    else if (upload) conversation.dropUpload(upload.id)
    field.focus()
    put(field, field.selectionStart, field.selectionEnd, kept.text)
    made = undefined
  }
</script>

<!-- There from the start, so that screen readers hear the change. -->
<div role="status" class="empty:hidden">
  {#if kept && (upload || (file && !file.messageId))}
    <p class="flex items-center gap-3 rounded-[14px] bg-field py-1.5 pr-1.5 pl-4 text-13">
      <span class="min-w-0 flex-1 [overflow-wrap:anywhere]">{t.paste.made(kept.name)}</span>
      <Button look="quiet" class="h-11 px-3" onclick={file || upload?.refusal ? back : undefined}>{t.paste.back}</Button>
    </p>
  {/if}
</div>
