<script lang="ts">
  import Switch from '../../ui/Switch.svelte'
  import ItemRow from '../ItemRow.svelte'

  type Props = { title: string; help: string; on: boolean; strong?: boolean; set: (on: boolean) => void }
  let { title, help, on, strong = false, set }: Props = $props()
</script>

<ItemRow {title} {strong} detail={help} wrap wholeTitle>
  {#snippet end()}<Switch aria-label={title} bind:checked={() => on, set} />{/snippet}
</ItemRow>
