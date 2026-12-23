<script lang="ts">
  import Bot from '../ui/Bot.svelte'
  import Button from '../ui/Button.svelte'
  import Icon from '../ui/Icon.svelte'
  import Tag from '../ui/Tag.svelte'
  import type { ReadyCardData } from './catalogue'
  import { may } from './may'
  import { r } from './words'

  type Props = { card: ReadyCardData; owned: boolean; onput?: () => void }
  let { card, owned, onput }: Props = $props()
</script>

<li class="flex min-h-52.5 flex-col gap-3.5 rounded-[26px] border border-line bg-card p-4.5">
  <div class="flex items-start gap-2">
    {#if card.bot}
      <Bot agent={card.ready} size={52} state="resting" still />
    {:else}
      <Icon name={card.icon} color={card.tone} size={52} />
    {/if}
    <span class="flex-1"></span>
    {#if owned}
      <Tag tone="green">{r.owned}</Tag>
    {:else if onput}
      <Button class="h-11 px-4" aria-label={r.putNamed(card.title)} onclick={onput}>{r.put}</Button>
    {/if}
  </div>
  <div class="flex flex-col gap-0.5">
    <h3 class="text-16 leading-[22px] font-semibold">{card.title}</h3>
    <p class="text-13 text-muted">{card.detail}</p>
  </div>
  <span class="flex-1"></span>
  <p class="flex items-center gap-[7px] text-13 text-muted">
    <Icon name="shield" size={15} />
    <span class="min-w-0 flex-1 truncate" title={may(card, r.may)}>{may(card, r.may)}</span>
  </p>
</li>
