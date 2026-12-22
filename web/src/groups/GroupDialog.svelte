<script lang="ts">
  import { untrack } from 'svelte'
  import type { Group } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import AgentToggles from '../ui/AgentToggles.svelte'
  import Dialog from '../ui/Dialog.svelte'
  import NameField from '../ui/NameField.svelte'

  type Props = { group: Group; onclose: () => void; onsave: (group: Group) => void }
  let { group, onclose, onsave }: Props = $props()

  let name = $state(untrack(() => group.name))
  let agentIds = $state.raw(untrack(() => group.agentIds))

  function save() {
    if (name.trim() !== '' && agentIds.length > 0) onsave({ ...group, name: name.trim(), agentIds })
  }
</script>

<Dialog title={t.groups.change(group.name)} submitLabel={t.form.save} {onclose} onsubmit={save}>
  <div class="flex flex-col gap-4">
    <NameField bind:value={name} maxlength={40} />
    <AgentToggles label={t.groups.agents} bind:agentIds />
  </div>
</Dialog>
