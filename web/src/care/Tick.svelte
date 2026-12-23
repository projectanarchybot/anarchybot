<script lang="ts">
  import Icon from '../ui/Icon.svelte'

  type Props = { checked: boolean; label: string }
  let { checked = $bindable(), label }: Props = $props()
</script>

<!-- The system's own checkbox, drawn as the square of the rest. -->
<span class="relative flex size-5.5 flex-none">
  <input
    type="checkbox"
    class="size-5.5 cursor-pointer appearance-none rounded-[7px] border-[1.5px] border-outline checked:border-0 checked:bg-blue"
    aria-label={label}
    bind:checked
  />
  {#if checked}<Icon name="check" size={14} class="pointer-events-none absolute top-1 left-1 text-white" />{/if}
</span>
