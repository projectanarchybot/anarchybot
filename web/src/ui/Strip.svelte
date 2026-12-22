<script lang="ts">
  import Bot from './Bot.svelte'
  import Icon from './Icon.svelte'
  import { more } from './moreIcons'
  import type { StripItem } from './strip'

  type Props = { items: StripItem[]; label: string }
  let { items, label }: Props = $props()
</script>

<!-- Work step by step, from left to right. It scrolls sideways when it does not fit, with the keys too. -->
<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
<ol class="flex items-start gap-1 overflow-x-auto py-0.5 [scrollbar-width:thin]" aria-label={label} tabindex="0">
  {#each items as item, index (index)}
    {#if index > 0}
      <li class={['mt-5 flex-none', items[index - 1]?.state === 'done' ? 'text-green-ink' : 'text-muted']} aria-hidden="true">
        <Icon name={more.arrowRight} size={16} />
      </li>
    {/if}
    <li class="relative flex min-w-24 flex-1 flex-col items-center gap-1 text-center" aria-current={item.state === 'now' ? 'step' : undefined}>
      <span class={['flex size-15 items-center justify-center rounded-full', item.state === 'now' && 'ring-2 ring-green', item.state === 'later' && 'opacity-60']}>
        {#if item.agent}
          <Bot agent={item.agent} size={52} />
        {:else}
          <span class="flex size-13 items-center justify-center rounded-full bg-field"><Icon name={more.user} size={18} /></span>
        {/if}
      </span>
      <span class="line-clamp-2 leading-5 font-semibold">{item.label}</span>
      {#if item.agent}<span class="sr-only">{item.agent.name}</span>{/if}
      <span class="line-clamp-2 text-12 leading-4 text-muted">{item.sub}</span>
    </li>
  {/each}
</ol>
