<script module lang="ts">
  import { later } from '../lib/lazy'

  const dialog = later(() => import('./NewFolderDialog.svelte'))
</script>

<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { NEW_CONVERSATION, TEAM } from '../lib/route'
  import { t } from '../lib/texts'
  import RowMenu from '../ui/RowMenu.svelte'

  /** What can be added under the channels: a conversation among bots, or a folder to keep them in. */
  type Props = { projectId: string }
  let { projectId }: Props = $props()

  const app = useApp()
  let naming = $state(false)
  const items = $derived([
    { name: t.newConversation, chosen: () => (location.hash = NEW_CONVERSATION) },
    { name: t.newFolder, chosen: () => (naming = true) },
    // A team brings new bots, which is for who takes care of how the bots work.
    ...(app.manages ? [{ name: t.newTeam, chosen: () => (location.hash = TEAM) }] : []),
  ])
</script>

<RowMenu icon="plus" iconSize={17} size={32} label={t.newGroup} {items} />
{#if naming}
  {#await dialog() then { default: NewFolderDialog }}
    <NewFolderDialog {projectId} onclose={() => (naming = false)} />
  {/await}
{/if}
