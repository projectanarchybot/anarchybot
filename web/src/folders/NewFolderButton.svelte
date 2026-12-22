<script module lang="ts">
  import { later } from '../lib/lazy'

  const dialog = later(() => import('./NewFolderDialog.svelte'))
</script>

<script lang="ts">
  import { t } from '../lib/texts'
  import IconButton from '../ui/IconButton.svelte'

  type Props = { projectId: string; size?: number; iconSize?: number }
  let { projectId, size = 40, iconSize = 18 }: Props = $props()

  let naming = $state(false)
</script>

<IconButton icon="folderPlus" label={t.newFolder} {size} {iconSize} onclick={() => (naming = true)} />
{#if naming}
  {#await dialog() then { default: NewFolderDialog }}
    <NewFolderDialog {projectId} onclose={() => (naming = false)} />
  {/await}
{/if}
