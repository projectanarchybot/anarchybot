<script lang="ts">
  import { now } from '../lib/clock.svelte'
  import { stopwatch } from '../lib/format'
  import type { BotState } from '../lib/state'
  import { t } from '../lib/texts'
  import Bot from './Bot.svelte'
  import Icon from './Icon.svelte'
  import { more } from './moreIcons'
  import type { StripItem } from './strip'

  /** `small` where there is little room, as on a phone: smaller drawings, bare arrowheads and no running time. */
  type Props = { items: StripItem[]; label: string; small?: boolean }
  let { items, label, small = false }: Props = $props()

  const face = ({ state, waiting }: StripItem): BotState =>
    state === 'done' ? 'done' : state === 'later' ? 'resting' : waiting ? 'waiting' : 'working'
  const tint = ({ state, waiting }: StripItem) =>
    state === 'done' ? 'text-blue-ink' : state === 'later' ? 'text-muted' : waiting ? 'text-orange-ink' : 'text-green-ink'
</script>

<!-- Work step by step, from left to right. It scrolls sideways when it does not fit, with the keys too. -->
<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
<ol class="flex items-start overflow-x-auto py-0.5 [scrollbar-width:thin]" aria-label={label} tabindex="0">
  {#each items as item, index (index)}
    {#if index > 0}
      {const reached = $derived(items[index - 1]?.state === 'done')}
      <li class={['flex flex-1 items-center justify-center', small ? 'h-12 min-w-4' : 'h-14 min-w-6']} aria-hidden="true">
        {#if !small}<span class={['h-0.5 flex-1 rounded-full', reached ? 'bg-green' : 'bg-line']}></span>{/if}
        <Icon name={more.chevronRight} size={16} class={reached ? 'text-green-ink' : 'text-outline'} />
      </li>
    {/if}
    <li class={['relative flex flex-col items-center gap-2 text-center', small ? 'w-19 min-w-16' : 'w-26 flex-none']} aria-current={item.state === 'now' ? 'step' : undefined}>
      {#if item.agent}
        <Bot agent={item.agent} size={small ? 48 : 56} state={face(item)} />
      {:else}
        <span class={['flex items-center justify-center rounded-full border-2 bg-panel text-13 font-semibold', small ? 'size-12' : 'size-14', item.waiting ? 'border-orange' : 'border-outline']}>
          {t.you}
        </span>
      {/if}
      <span class="line-clamp-2 text-14 leading-[19px] font-semibold">{item.label}</span>
      {#if item.agent}<span class="sr-only">{item.agent.name}</span>{/if}
      <span class={['line-clamp-2 text-12 font-medium tabular-nums', tint(item)]}>
        {small && !item.agent && item.state === 'later' ? t.you : item.sub}{item.since && !small ? `, ${stopwatch(now() - item.since)}` : ''}
      </span>
    </li>
  {/each}
</ol>
