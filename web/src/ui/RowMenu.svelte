<script lang="ts">
  import { tick, type Snippet } from 'svelte'
  import { narrow } from '../lib/app.svelte'
  import type { AgentColor } from '../lib/protocol'
  import { hangUnder } from './hang'
  import Icon from './Icon.svelte'
  import IconButton from './IconButton.svelte'
  import type { IconSource } from './icons'
  import Popover from './Popover.svelte'

  /** `checked` marks the one in use where the menu chooses among them. */
  /** `key` tells apart two items that may have the same name. */
  type Item = { name: string; key?: string; icon?: IconSource; color?: AgentColor; /** Said at the end, quietly. */ detail?: string; checked?: boolean; danger?: boolean; chosen: () => void }
  type Props = {
    label: string
    size?: number
    icon?: IconSource
    iconSize?: number
    look?: 'bare' | 'muted'
    items: Item[]
    /** Draws the button in place of the usual one; it opens the menu of the id it is given. */
    trigger?: Snippet<[string]>
    /** What the menu is of, said at the top of it where it rises from below. */
    header?: Snippet
    /** What goes above the items, given the way to close the menu. */
    above?: Snippet<[() => void]>
    width?: number
    /** Before it shows, for items that depend on how things stand then. */
    onopen?: () => void
    /** Where it hangs, when not under its button. */
    place?: (menu: HTMLElement, opener: HTMLElement) => void
    /**
     * Stays open when the finger that opened it is lifted, which a popover that closes by itself
     * would not: a touch outside or Escape closes it.
     */
    stays?: boolean
  }
  let {
    label,
    size = 40,
    icon = 'ellipsis',
    iconSize,
    look = 'bare',
    items,
    trigger,
    header,
    above,
    width = 224,
    onopen,
    place = hangUnder,
    stays = false,
  }: Props = $props()

  const id = $props.id()

  let menu = $state<HTMLElement>()
  let opener = $state<HTMLElement>()

  /** The menu goes first, so that the focus is back on its button before anything else opens. */
  function choose(item: Item) {
    menu?.hidePopover()
    item.chosen()
  }

  export const close = (): void => menu?.hidePopover()

  export function open(fromKeys = false): void {
    if (menu?.matches(':popover-open')) return
    menu?.showPopover()
    if (fromKeys) void tick().then(() => menu?.querySelector('button')?.focus())
  }

  function touched({ target, clientX, clientY }: MouseEvent) {
    if (target !== menu) return
    const box = menu!.getBoundingClientRect()
    if (clientX < box.left || clientX > box.right || clientY < box.top || clientY > box.bottom) menu!.hidePopover()
  }
</script>

<!-- What can be done with one line of a list, or added under a title, behind one button. -->
<span class={['flex', trigger ? 'min-w-0' : 'flex-none']} bind:this={opener}>
  {#if trigger}
    {@render trigger(id)}
  {:else}
    <IconButton {icon} {label} {size} {iconSize} {look} popovertarget={id} />
  {/if}
</span>
<Popover
  {id}
  style="--width: {width}px"
  sheet
  bind:element={menu}
  popover={stays ? 'manual' : 'auto'}
  onbeforetoggle={(event) => {
    if (event.newState !== 'open' || !menu || !opener) return
    onopen?.()
    place(menu, opener)
  }}
  onclick={stays ? touched : undefined}
  onkeydown={stays ? (event) => event.key === 'Escape' && menu?.hidePopover() : undefined}
>
  {#if header && narrow.current}<div class="px-3.5 pb-3">{@render header()}</div>{/if}
  {@render above?.(() => menu?.hidePopover())}
  <ul class="flex flex-col gap-1">
    {#each items as item (item.key ?? item.name)}
      <li>
        <button
          type="button"
          class={[
            'flex h-12 w-full items-center gap-3.5 rounded-2xl px-3.5 text-left font-medium hover:bg-field focus-visible:bg-field max-mid:text-16',
            item.icon ? 'max-mid:h-14' : 'max-mid:h-16',
            item.danger && 'text-red-ink',
            item.checked && 'bg-field',
          ]}
          aria-current={item.checked ? 'true' : undefined}
          onclick={() => choose(item)}
        >
          {#if item.icon}<Icon name={item.icon} color={item.color} size={item.color ? 24 : 20} />{/if}
          <span class="min-w-0 flex-1">{item.name}</span>
          {#if item.detail}<span class="text-13 font-normal text-muted tabular-nums">{item.detail}</span>{/if}
          {#if item.checked}<Icon name="check" size={18} class="text-blue-ink" />{/if}
        </button>
      </li>
    {/each}
  </ul>
</Popover>
