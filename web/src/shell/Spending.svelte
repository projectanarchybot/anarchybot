<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import type { Workspace } from '../lib/protocol'
  import { spendCard } from './parts'

  type Props = { workspace: Workspace; brief?: boolean }
  let { workspace, brief = false }: Props = $props()

  const app = useApp()
</script>

<!-- What the month cost, with the advanced mode on. -->
{#if app.advanced && workspace.spend}
  {#await spendCard() then { default: SpendCard }}<SpendCard spend={workspace.spend} {brief} />{/await}
{/if}
