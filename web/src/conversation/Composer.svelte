<script lang="ts">
  import type { KeyboardEventHandler } from 'svelte/elements'
  import { narrow, touch, useApp } from '../lib/app.svelte'
  import type { ConversationView } from '../lib/conversation.svelte'
  import { choices, mentionAt } from '../lib/mention'
  import type { Agent } from '../lib/protocol'
  import { t } from '../lib/texts'
  import IconButton from '../ui/IconButton.svelte'
  import MessageField from '../ui/MessageField.svelte'
  import MentionMenu, { optionId } from './MentionMenu.svelte'

  type Props = {
    conversation: ConversationView
    field?: HTMLTextAreaElement
    onsend: (text: string) => void
    /** Absent when files cannot be attached. */
    onattach?: () => void
  }
  let { conversation, field = $bindable(), onsend, onattach }: Props = $props()

  const MENU = 'call-someone'

  const app = useApp()
  const size = $derived(narrow.current ? 44 : 40)

  let caret = $state(0)
  let focused = $state(false)
  /** Where the @ is whose list was closed with Escape. */
  let closedAt = $state<number | undefined>()

  const mention = $derived(focused ? mentionAt(conversation.draft, caret) : undefined)
  const menu = $derived.by(() => {
    if (!mention || mention.start === closedAt) return undefined
    const agents = choices(app.workspace?.agents ?? [], conversation.agentIds, mention.query)
    // With no agent to call at all, there is no name to say is missing.
    if (agents === 'whole' || (agents.length === 0 && mention.query === '')) return undefined
    return { ...mention, agents }
  })
  /** Goes back to the first one whenever what is typed changes. */
  let at = $derived(mention && !touch.current ? 0 : -1)
  const marked = $derived(menu?.agents[at])

  function look() {
    caret = field?.selectionStart ?? 0
    if (!mention) closedAt = undefined
  }

  function pick(agent: Agent) {
    if (!field || !menu) return
    const spaced = field.value.charAt(caret) === ' '
    field.setRangeText(`@${agent.name}${spaced ? '' : ' '}`, menu.start, caret, 'end')
    conversation.draft = field.value
    look()
  }

  const onkeydown: KeyboardEventHandler<HTMLTextAreaElement> = (event) => {
    if (!menu || event.isComposing) return
    const count = menu.agents.length
    if (event.key === 'Escape') closedAt = menu.start
    else if (event.key === 'ArrowDown' && count > 0) at = (at + 1) % count
    else if (event.key === 'ArrowUp' && count > 0) at = at <= 0 ? count - 1 : at - 1
    else if (event.key === 'Enter' && !event.shiftKey && marked) pick(marked)
    else return
    event.preventDefault()
  }

  function send() {
    const text = conversation.draft.trim()
    if (text !== '') {
      onsend(text)
      conversation.draft = ''
      closedAt = undefined
    }
    field?.focus()
  }
</script>

<form
  class="relative flex min-h-15 items-end gap-2.5 rounded-[30px] bg-card p-2.5 shadow-[0_6px_20px_#0000000f] outline-1 -outline-offset-1 outline-outline focus-within:outline-2 focus-within:-outline-offset-2 focus-within:outline-blue max-mid:gap-1.5 max-mid:bg-panel max-mid:p-2"
  onsubmit={(event) => {
    event.preventDefault()
    send()
  }}
>
  {#if menu}<MentionMenu id={MENU} {conversation} agents={menu.agents} query={menu.query} {at} onpick={pick} />{/if}
  <IconButton icon="paperclip" label={t.attach} {size} disabled={!onattach} onclick={onattach} />
  <MessageField
    class="my-[8.5px] max-h-40 min-h-[23px] min-w-0 flex-1 text-15 max-mid:my-[11px] max-mid:text-16"
    rows={1}
    aria-label={t.writeToTeamShort}
    aria-autocomplete="list"
    aria-controls={menu && menu.agents.length > 0 ? MENU : undefined}
    aria-activedescendant={marked && optionId(marked.id)}
    placeholder={narrow.current ? t.writeToTeamShort : t.writeToTeam}
    bind:value={conversation.draft}
    bind:element={field}
    oninput={look}
    onkeyup={look}
    onclick={look}
    onfocus={() => {
      focused = true
      look()
    }}
    onblur={() => (focused = false)}
    {onkeydown}
    onsend={send}
  />
  <IconButton icon="arrowUp" label={t.send} look="strong" type="submit" {size} />
</form>
