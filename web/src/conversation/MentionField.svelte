<script lang="ts">
  import { tick } from 'svelte'
  import type { HTMLTextareaAttributes, KeyboardEventHandler } from 'svelte/elements'
  import { touch, useApp } from '../lib/app.svelte'
  import { choices, EVERYONE_ID, mentionAt, offersEveryone, optionId } from '../lib/mention'
  import type { Activity, Agent } from '../lib/protocol'
  import { newAgentHref } from '../lib/route'
  import { t } from '../lib/texts'
  import MessageField from '../ui/MessageField.svelte'
  import { loadConversing } from './loadConversing'

  type Props = Omit<HTMLTextareaAttributes, 'value'> & {
    value: string
    element?: HTMLTextAreaElement
    onsend: () => void
    /** Who is already in, listed first. */
    presentIds: string[]
    activities?: Activity[]
    /** The list takes room below the field, instead of floating over what is above. */
    inline?: boolean
    onpick?: (agent: Agent) => void
  }
  let { value = $bindable(), element = $bindable(), presentIds, activities = [], inline = false, onpick, ...rest }: Props = $props()

  const app = useApp()
  const id = $props.id()

  // Whoever was sent here to write finds the field ready for it.
  $effect(() => {
    if (!element || !app.wantsToWrite) return
    app.wantsToWrite = false
    element.focus()
  })

  let caret = $state(0)
  let focused = $state(false)
  /** Where the @ is whose list was closed with Escape. */
  let closedAt = $state<number | undefined>()

  const mention = $derived(focused ? mentionAt(value, caret) : undefined)
  const menu = $derived.by(() => {
    if (!mention || mention.start === closedAt) return undefined
    const team = app.workspace?.agents ?? []
    const agents = choices(team, presentIds, mention.query)
    const everyone = offersEveryone(team, presentIds, mention.query, t.everyone)
    // With no agent to call at all, there is no name to say is missing.
    const none = agents.length === 0 && !everyone && mention.query === ''
    if (agents === 'whole' || everyone === 'whole' || none) return undefined
    return { ...mention, agents, everyone }
  })
  /** Goes back to the first one whenever what is typed changes. */
  let at = $derived(mention && !touch.current ? 0 : -1)
  /** The row of everyone is after the bots. */
  const count = $derived(menu ? menu.agents.length + (menu.everyone ? 1 : 0) : 0)
  const marked = $derived(menu?.agents[at])
  const markedId = $derived(menu?.everyone && at === menu.agents.length ? EVERYONE_ID : marked?.id)

  function look() {
    caret = element?.selectionStart ?? 0
    if (!mention) closedAt = undefined
  }

  function write(name: string) {
    if (!element || !menu) return
    const spaced = element.value.charAt(caret) === ' '
    element.setRangeText(`@${name}${spaced ? '' : ' '}`, menu.start, caret, 'end')
    value = element.value
    look()
  }

  function pick(agent: Agent) {
    if (!menu) return
    write(agent.name)
    onpick?.(agent)
  }

  const listButton = () => document.querySelector<HTMLElement>('[data-mentions] button')

  const onkeydown: KeyboardEventHandler<HTMLTextAreaElement> = (event) => {
    if (!menu || event.isComposing) return
    if (event.key === 'Escape') closedAt = menu.start
    else if (event.key === 'ArrowDown' && count > 0) at = (at + 1) % count
    else if (event.key === 'ArrowUp' && count > 0) at = at <= 0 ? count - 1 : at - 1
    else if (event.key === 'Enter' && !event.shiftKey && marked) pick(marked)
    else if (event.key === 'Enter' && !event.shiftKey && markedId) write(t.everyone)
    // With nobody of that name, Tab goes to the button of the list: one typed before the list came waits for it.
    else if (event.key === 'Tab' && !event.shiftKey && count === 0 && !listButton()) void loadConversing().then(tick).then(() => listButton()?.focus())
    else return
    event.preventDefault()
  }

  /** Moving into the list, with Tab to its button, keeps it open. */
  function leave({ relatedTarget }: FocusEvent) {
    if (!(relatedTarget instanceof Element) || !relatedTarget.closest('[data-mentions]')) focused = false
  }
</script>

<MessageField
  aria-autocomplete="list"
  aria-controls={count > 0 ? id : undefined}
  aria-activedescendant={markedId && optionId(markedId)}
  bind:value
  bind:element
  oninput={look}
  onkeyup={look}
  onclick={look}
  onfocus={() => {
    focused = true
    look()
  }}
  onblur={leave}
  {onkeydown}
  {...rest}
/>
{#if menu}
  {#await loadConversing() then { MentionMenu }}
    <MentionMenu
      {id}
      agents={menu.agents}
      query={menu.query}
      {at}
      {presentIds}
      {activities}
      {inline}
      onpick={pick}
      everyone={menu.everyone === true}
      oneveryone={() => write(t.everyone)}
      oncreate={() => (location.hash = newAgentHref(menu?.query))}
      onblur={leave}
    />
  {/await}
{/if}
