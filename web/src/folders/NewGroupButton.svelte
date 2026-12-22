<script module lang="ts">
  import { later } from '../lib/lazy'

  const dialog = later(() => import('./NewFolderDialog.svelte'))
</script>

<script lang="ts">
  import { NEW_CONVERSATION } from '../lib/route'
  import { t } from '../lib/texts'
  import RowMenu from '../ui/RowMenu.svelte'

  /** What can be added under the groups: a conversation among bots, or a folder to keep them in. */
  type Props = { projectId: string }
  let { projectId }: Props = $props()

  let naming = $state(false)
  const items = [
    { name: t.newConversation, chosen: () => (location.hash = NEW_CONVERSATION) },
    { name: t.newFolder, chosen: () => (naming = true) },
  ]
</script>

<RowMenu icon="plus" iconSize={17} size={32} label={t.newGroup} {items} />
{#if naming}
  {#await dialog() then { default: NewFolderDialog }}
    <NewFolderDialog {projectId} onclose={() => (naming = false)} />
  {/await}
{/if}
