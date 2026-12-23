<script lang="ts">
  import type { Snippet } from 'svelte'
  import { hangUnder } from './hang'
  import IconButton from './IconButton.svelte'
  import type { IconSource } from './icons'
  import Popover from './Popover.svelte'

  type Item = { name: string; danger?: boolean; chosen: () => void }
  /** `trigger` draws the button in place of the usual one; it opens the menu of the id it is given. */
  type Props = { label: string; size?: number; icon?: IconSource; iconSize?: number; items: Item[]; trigger?: Snippet<[string]> }
  let { label, size = 40, icon = 'ellipsis', iconSize, items, trigger }: Props = $props()

  const id = $props.id()

  let menu = $state<HTMLElement>()
  let opener = $state<HTMLElement>()

  /** The menu goes first, so that the focus is back on its button before anything else opens. */
  function choose(item: Item) {
    menu?.hidePopover()
    item.chosen()
  }
</script>

<!-- What can be done with one line of a list, or added under a title, behind one button. -->
<span class={['flex', trigger ? 'min-w-0' : 'flex-none']} bind:this={opener}>
  {#if trigger}
    {@render trigger(id)}
  {:else}
    <IconButton {icon} {label} {size} {iconSize} popovertarget={id} />
  {/if}
</span>
<Popover
  {id}
  style="--width: 224px"
  sheet
  bind:element={menu}
  onbeforetoggle={(event) => event.newState === 'open' && menu && opener && hangUnder(menu, opener)}
>
  <ul class="flex flex-col gap-1">
    {#each items as item (item.name)}
      <li>
        <button
          type="button"
          class={[
            'flex h-12 w-full items-center rounded-2xl px-3.5 text-left font-medium hover:bg-field focus-visible:bg-field max-mid:h-16 max-mid:text-16',
            item.danger && 'text-red-ink',
          ]}
          onclick={() => choose(item)}
        >
          {item.name}
        </button>
      </li>
    {/each}
  </ul>
</Popover>
