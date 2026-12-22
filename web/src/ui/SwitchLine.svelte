<script lang="ts">
  import type { Snippet } from 'svelte'
  import Switch from './Switch.svelte'

  type Props = {
    /** Drawn before the words. */
    lead?: Snippet
    name: string
    help?: string
    disabled?: boolean
    get: () => boolean
    set: (on: boolean) => void
  }
  let { lead, name, help, disabled = false, get, set }: Props = $props()
</script>

<!-- The whole line turns the switch, so a finger has room. -->
<label class="flex min-h-12 cursor-pointer items-center gap-3">
  {@render lead?.()}
  <span class="flex min-w-0 flex-1 flex-col">
    <span class="leading-5 font-medium">{name}</span>
    {#if help !== undefined}<span class="text-12 text-muted">{help}</span>{/if}
  </span>
  <Switch {disabled} bind:checked={get, set} />
</label>
