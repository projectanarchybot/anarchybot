<script lang="ts">
  import type { Snippet } from 'svelte'
  import Icon from './Icon.svelte'

  /** `start` is a face or a picture between the box and the name. */
  type Props = { name: string; detail?: string; checked: boolean; disabled?: boolean; start?: Snippet }
  let { name, detail, checked = $bindable(), disabled = false, start }: Props = $props()
</script>

<!-- One of the things that may go or come, taken or left by touching its line. -->
<label class={['flex min-h-11 items-center gap-3', disabled ? 'cursor-default' : 'cursor-pointer', detail && 'min-h-13']}>
  <span class="relative flex size-5.5 flex-none items-center justify-center">
    <input type="checkbox" class="peer size-5.5 appearance-none rounded-[7px] border-[1.5px] border-outline checked:border-blue checked:bg-blue" {disabled} bind:checked />
    <Icon name="check" size={14} class="pointer-events-none absolute text-white opacity-0 peer-checked:opacity-100" />
  </span>
  {@render start?.()}
  <span class="flex min-w-0 flex-col">
    <span class="font-medium [overflow-wrap:anywhere]">{name}</span>
    {#if detail}<span class="text-13 text-muted">{detail}</span>{/if}
  </span>
</label>
