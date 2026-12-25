<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import type { Workspace } from '../lib/protocol'
  import { projectMenu } from './parts'

  type Props = { workspace: Workspace }
  let { workspace }: Props = $props()

  const app = useApp()
</script>

<!-- The project the bots work in, with the advanced mode on. -->
{#if app.advanced}
  {#await projectMenu()}
    <div class="h-13 flex-none rounded-[18px] surface"></div>
  {:then { default: ProjectMenu }}
    <ProjectMenu {workspace} />
  {/await}
{/if}
