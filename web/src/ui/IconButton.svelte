<script lang="ts">
  import Icon from './Icon.svelte'
  import type { IconSource } from './icons'

  const LOOKS = {
    bare: '',
    outline: 'border border-line',
    raised: 'border border-line bg-panel',
    field: 'bg-field',
    marked: 'bg-blue-soft text-blue-ink',
    tinted: 'text-blue-ink',
    muted: 'text-muted',
    strong: 'bg-strong text-on-strong',
  }

  type Props = {
    icon: IconSource
    /** Said by screen readers and shown when the pointer rests on it. */
    label: string
    /** The key that does the same, told with the label. */
    keys?: string
    look?: keyof typeof LOOKS
    /** At least 44 where fingers press. */
    size?: number
    iconSize?: number
    /** Goes to an address, instead of doing something here. */
    href?: string
    type?: 'button' | 'submit'
    disabled?: boolean
    /** For one that stays on: said as pressed or not. */
    pressed?: boolean
    /** The id of the popover it opens and closes. */
    popovertarget?: string
    onclick?: (event: MouseEvent) => void
    /** For what is held down, as to talk. */
    onpointerdown?: (event: PointerEvent) => void
  }
  let { icon, label, keys, look = 'bare', size = 40, iconSize = 18, href, type = 'button', disabled, pressed, popovertarget, onclick, onpointerdown }: Props = $props()
</script>

<!-- svelte-ignore a11y_no_static_element_interactions (it is always a real link or a real button) -->
<svelte:element
  this={href ? 'a' : 'button'}
  class={['flex flex-none items-center justify-center rounded-full disabled:opacity-40', LOOKS[look]]}
  style:width="{size}px"
  style:height="{size}px"
  aria-label={label}
  aria-keyshortcuts={keys}
  title={keys ? `${label} (${keys})` : label}
  {href}
  type={href ? undefined : type}
  {disabled}
  aria-pressed={pressed}
  {popovertarget}
  {onclick}
  {onpointerdown}
  oncontextmenu={onpointerdown && ((event: Event) => event.preventDefault())}
  style:touch-action={onpointerdown && 'none'}
>
  <Icon name={icon} size={iconSize} />
</svelte:element>
