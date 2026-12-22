<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import type { Group } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import BadgeStack from '../ui/BadgeStack.svelte'
  import Confirm from '../ui/Confirm.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import Modal from '../ui/Modal.svelte'
  import GroupDialog from './GroupDialog.svelte'

  type Props = { groups: Group[]; onchange: (group: Group) => void; onremove: (id: string) => void; onclose: () => void }
  let { groups, onchange, onremove, onclose }: Props = $props()

  const app = useApp()
  const titleId = $props.id()

  let changing = $state.raw<Group>()
  let removing = $state.raw<Group>()
</script>

<Modal labelledby={titleId} width={440} {onclose}>
  <div class="flex min-h-0 flex-col gap-3 overflow-y-auto p-6 max-mid:p-5">
    <header class="flex items-center gap-3">
      <h2 class="min-w-0 flex-1 text-20 font-semibold" id={titleId}>{t.groups.title}</h2>
      <IconButton icon="x" label={t.close} look="outline" size={44} onclick={onclose} />
    </header>
    <ul>
      {#each groups as group (group.id)}
        <li class="flex min-h-14 items-center gap-3">
          <BadgeStack agents={app.agentsOf(group.agentIds)} size={24} />
          <span class="min-w-0 flex-1 truncate font-medium">{group.name}</span>
          <IconButton icon="pencil" label={t.groups.change(group.name)} size={44} onclick={() => (changing = group)} />
          <IconButton icon="trash" label={t.groups.remove(group.name)} size={44} onclick={() => (removing = group)} />
        </li>
      {:else}
        <li class="text-muted">{t.groups.none}</li>
      {/each}
    </ul>
  </div>
</Modal>

{#if changing}
  <GroupDialog
    group={changing}
    onclose={() => (changing = undefined)}
    onsave={(group) => {
      changing = undefined
      onchange(group)
    }}
  />
{/if}
{#if removing}
  {const group = $derived(removing)}
  <Confirm
    icon="trash"
    title={t.groups.remove(group.name)}
    text={t.groups.removeText}
    confirmLabel={t.groups.removeConfirm}
    onconfirm={() => {
      // Before letting it go: `group` follows `removing`.
      onremove(group.id)
      removing = undefined
    }}
    oncancel={() => (removing = undefined)}
  />
{/if}
