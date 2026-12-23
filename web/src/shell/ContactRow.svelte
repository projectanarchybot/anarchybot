<script lang="ts">
  import type { Snippet } from 'svelte'
  import { t } from '../lib/texts'
  import Dots from '../ui/Dots.svelte'
  import { pinMark, silentMark } from './arrange'

  type Props = {
    href: string
    current: boolean
    /** A bot, or the bots of a group, in a square of 44. */
    lead: Snippet
    name: string
    /** At the end of the line of the name. */
    when?: string
    /** Someone here is answering: said in place of the hour while it lasts. */
    answering?: boolean
    /** Kept on top of the list, which a small pin beside the hour says. */
    pinned?: boolean
    /** Its notices were turned off, which a cut bell beside the hour says. */
    muted?: boolean
    /** Marked by the person to be read later. */
    unread?: boolean
    /** Under the name, with what follows it. */
    children: Snippet
    draggable?: boolean
    ondragstart?: (event: DragEvent) => void
  }
  let { href, current, lead, name, when, answering = false, pinned, muted, unread, children, draggable, ondragstart }: Props = $props()
</script>

<!-- One bot or one group, as a person in a chat. -->
<a
  {href}
  class={['flex h-15.5 items-center gap-3 rounded-[20px] px-2.5', current && 'bg-card shadow-[0_1px_3px_#0000001a]']}
  aria-current={current ? 'page' : undefined}
  {draggable}
  {ondragstart}
>
  <span class="relative size-11 flex-none">{@render lead()}</span>
  <span class="flex min-w-0 flex-1 flex-col gap-px">
    <span class="flex items-center gap-2">
      <span class="min-w-0 flex-1 truncate text-15 leading-5 font-semibold">{name}</span>
      {#if pinned}{#await pinMark() then { default: PinMark }}<PinMark />{/await}{/if}
      {#if muted}{#await silentMark() then { default: SilentMark }}<SilentMark />{/await}{/if}
      {#if answering}
        <span class="flex-none" data-when><Dots size={4} class="py-1 text-green-ink" /></span>
      {:else if when}<span class="flex-none text-12 text-muted tabular-nums" data-when>{when}</span>{/if}
      {#if unread}<span class="size-2.5 flex-none rounded-full bg-orange"><span class="sr-only">{t.unread}</span></span>{/if}
    </span>
    <span class="flex items-center gap-1.5">{@render children()}</span>
  </span>
</a>
