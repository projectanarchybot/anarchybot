<script lang="ts">
  import type { Snippet } from 'svelte'
  import { t } from '../lib/page-texts'
  import type { Agent } from '../lib/protocol'
  import Bot from '../ui/Bot.svelte'
  import Icon from '../ui/Icon.svelte'
  import type { IconSource } from '../ui/icons'
  import RowMenu from '../ui/RowMenu.svelte'

  const TONES = {
    orange: ['bg-orange', 'text-orange-ink'],
    violet: ['bg-violet', 'text-violet-ink'],
    green: ['bg-green', 'text-green-ink'],
    blue: ['bg-blue', 'text-blue-ink'],
  }

  type Props = {
    label: string
    tone: keyof typeof TONES
    icon?: IconSource
    /** Who does it, in place of the drawing of the block. */
    agent?: Agent
    items?: { name: string; danger?: boolean; chosen: () => void }[]
    children: Snippet
  }
  let { label, tone, icon, agent, items = [], children }: Props = $props()

  const [fill, ink] = $derived(TONES[tone])
</script>

<!-- One part of the sentence. The one being changed has the blue line. -->
<li class="flex w-full items-center gap-4 rounded-[24px] border border-line bg-card p-4.5 shadow-[0_4px_14px_#0000000d] focus-within:border-blue focus-within:outline focus-within:outline-blue max-mid:gap-3 max-mid:p-3.5">
  {#if agent}
    <Bot {agent} size={56} state="listening" />
  {:else if icon}
    <span class={['flex size-14 flex-none items-center justify-center rounded-[18px] text-white', fill]}><Icon name={icon} size={26} /></span>
  {/if}
  <div class="flex min-w-0 flex-1 flex-col gap-1">
    <h2 class={['text-14 font-semibold', ink]}>{label}</h2>
    <div class="flex flex-wrap items-center gap-2 text-16">{@render children()}</div>
  </div>
  {#if items.length > 0}<RowMenu label={t.automations.more(label)} {items} />{/if}
</li>
