<script lang="ts">
  import type { Snippet } from 'svelte'
  import Switch from './Switch.svelte'

  type Props = {
    lead: Snippet
    name: string
    help: string
    checked: boolean
    onchange: (on: boolean) => void
  }
  let { lead, name, help, checked, onchange }: Props = $props()
</script>

<!-- The whole line turns the switch, so a finger has room. -->
<label class="flex min-h-12 cursor-pointer items-center gap-3">
  {@render lead()}
  <span class="flex min-w-0 flex-1 flex-col">
    <span class="leading-5 font-medium">{name}</span>
    <span class="text-12 text-muted">{help}</span>
  </span>
  <Switch bind:checked={() => checked, onchange} />
</label>
