<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import type { Group } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import BadgeStack from '../ui/BadgeStack.svelte'
  import IconButton from '../ui/IconButton.svelte'

  type Props = {
    groups: Group[]
    chosen: string[]
    onchoose: (group: Group) => void
    onmanage: () => void
  }
  let { groups, chosen, onchoose, onmanage }: Props = $props()

  const app = useApp()
  const titleId = $props.id()

  const isChosen = ({ agentIds }: Group) => agentIds.length === chosen.length && agentIds.every((id) => chosen.includes(id))
</script>

<div class="flex flex-col gap-2">
  <h3 class="text-13 font-medium text-muted" id={titleId}>{t.groups.title}</h3>
  <div class="flex flex-wrap items-center gap-2" role="group" aria-labelledby={titleId}>
    {#each groups as group (group.id)}
      <button
        type="button"
        class={[
          'flex h-12 min-w-0 items-center gap-2.5 rounded-full bg-card pr-4 pl-3 font-medium ring-inset',
          isChosen(group) ? 'ring-2 ring-blue' : 'ring-1 ring-line',
        ]}
        aria-pressed={isChosen(group)}
        onclick={() => onchoose(group)}
      >
        <BadgeStack agents={app.agentsOf(group.agentIds)} size={24} />
        <span class="truncate">{group.name}</span>
      </button>
    {/each}
    <IconButton icon="ellipsis" label={t.groups.manage} look="outline" size={44} onclick={onmanage} />
  </div>
</div>
