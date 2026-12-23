<script module lang="ts">
  import { later } from '../lib/lazy'

  // Only once someone types an @.
  const mentionMenu = later(() => import('./MentionMenu.svelte'))
</script>

<script lang="ts">
  import type { HTMLTextareaAttributes, KeyboardEventHandler } from 'svelte/elements'
  import { touch, useApp } from '../lib/app.svelte'
  import { choices, mentionAt, optionId } from '../lib/mention'
  import type { Activity, Agent } from '../lib/protocol'
  import { newAgentHref } from '../lib/route'
  import MessageField from '../ui/MessageField.svelte'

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
    const agents = choices(app.workspace?.agents ?? [], presentIds, mention.query)
    // With no agent to call at all, there is no name to say is missing.
    if (agents === 'whole' || (agents.length === 0 && mention.query === '')) return undefined
    return { ...mention, agents }
  })
  /** Goes back to the first one whenever what is typed changes. */
  let at = $derived(mention && !touch.current ? 0 : -1)
  const marked = $derived(menu?.agents[at])

  function look() {
    caret = element?.selectionStart ?? 0
    if (!mention) closedAt = undefined
  }

  function pick(agent: Agent) {
    if (!element || !menu) return
    const spaced = element.value.charAt(caret) === ' '
    element.setRangeText(`@${agent.name}${spaced ? '' : ' '}`, menu.start, caret, 'end')
    value = element.value
    onpick?.(agent)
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

  /** Moving into the list, with Tab to its button, keeps it open. */
  function leave({ relatedTarget }: FocusEvent) {
    if (!(relatedTarget instanceof Element) || !relatedTarget.closest('[data-mentions]')) focused = false
  }
</script>

<MessageField
  aria-autocomplete="list"
  aria-controls={menu && menu.agents.length > 0 ? id : undefined}
  aria-activedescendant={marked && optionId(marked.id)}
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
  {#await mentionMenu() then { default: MentionMenu }}
    <MentionMenu
      {id}
      agents={menu?.agents ?? []}
      query={menu?.query ?? ''}
      {at}
      {presentIds}
      {activities}
      {inline}
      onpick={pick}
      oncreate={() => (location.hash = newAgentHref(menu?.query))}
      onblur={leave}
    />
  {/await}
{/if}
