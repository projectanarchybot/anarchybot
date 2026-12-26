<script lang="ts" generics="Value">
  import type { ComponentProps } from 'svelte'
  import Icon from '../ui/Icon.svelte'
  import BotRow from './BotRow.svelte'

  type Props = Pick<ComponentProps<typeof BotRow>, 'title' | 'detail' | 'wrap' | 'lead' | 'class'> & {
    /** Of the choices that are one question. */
    name: string
    /** One of those `picked` can hold, which is what says their type. */
    value: NoInfer<Value>
    picked: Value
  }
  let { name, value, picked = $bindable(), class: extra, ...row }: Props = $props()
</script>

<!-- One of a few choices, the whole line taking it. -->
<BotRow as="label" class={['relative', extra]} {...row}>
  {#snippet end()}
    <input type="radio" class="absolute inset-0 cursor-pointer appearance-none rounded-[18px]" {name} {value} bind:group={picked} />
    {#if picked === value}<Icon name="check" size={20} class="text-blue-ink" />{/if}
  {/snippet}
</BotRow>
