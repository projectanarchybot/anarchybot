<script lang="ts">
  import type { Snippet } from 'svelte'
  import { t } from '../lib/texts'
  import { pinMark, silentMark } from './arrange'

  type Props = {
    href: string
    current: boolean
    /** A face, or the sign of a channel. */
    lead: Snippet
    name: string
    /** The shorter line of a channel; a bot has its face. */
    channel?: boolean
    /** Stronger letters, for what asks to be looked at. */
    strong?: boolean
    /** Shown when the pointer rests on it: what it is doing. */
    hint?: string
    /** Kept on top of the list, which a small pin says. */
    pinned?: boolean
    /** Its notices were turned off, which a cut bell says. */
    muted?: boolean
    /** Marked by the person to be read later. */
    unread?: boolean
    /** At the end of the line. */
    children?: Snippet
    draggable?: boolean
    ondragstart?: (event: DragEvent) => void
  }
  let { href, current, lead, name, channel = false, strong = false, hint, pinned, muted, unread, children, draggable, ondragstart }: Props = $props()
</script>

<!-- One bot or one channel, on one line. -->
<a
  {href}
  class={[
    'flex items-center',
    channel ? 'min-h-9.25 gap-3 rounded-[13px] px-3' : 'min-h-11.5 gap-[11px] rounded-[14px] px-[9px]',
    current && 'bg-card shadow-[0_1px_3px_#0000001a]',
  ]}
  aria-current={current ? 'page' : undefined}
  title={hint}
  {draggable}
  {ondragstart}
>
  {@render lead()}
  <span class={['min-w-0 flex-auto truncate text-15 leading-5', strong ? 'font-semibold' : 'font-medium']}>{name}</span>
  {#if pinned}{#await pinMark() then { default: PinMark }}<PinMark />{/await}{/if}
  {#if muted}{#await silentMark() then { default: SilentMark }}<SilentMark />{/await}{/if}
  {#if unread}<span class="size-2 flex-none rounded-full bg-orange"><span class="sr-only">{t.unread}</span></span>{/if}
  {@render children?.()}
</a>
