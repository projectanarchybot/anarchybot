<script lang="ts">
  import ToolList from '../agents/ToolList.svelte'
  import type { NameProblem } from '../lib/agents'
  import type { Profile } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import AgentBadge from '../ui/AgentBadge.svelte'
  import Field from '../ui/Field.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import Segmented from '../ui/Segmented.svelte'
  import SwitchLine from '../ui/SwitchLine.svelte'

  /** An agent the coordinator proposed, as the person wants it before it exists. */
  type Props = { profile: Profile; problem?: NameProblem; onremove: () => void }
  let { profile = $bindable(), problem, onremove }: Props = $props()

  const id = $props.id()
</script>

<li class="card" aria-labelledby="{id}-name">
  <div class="flex items-center gap-3">
    <AgentBadge agent={profile} size={40} />
    <h3 class="min-w-0 flex-1 truncate text-16 font-semibold" id="{id}-name">{profile.name}</h3>
    <IconButton icon="x" label={t.takeOut(profile.name)} look="outline" size={40} onclick={onremove} />
  </div>
  <Field label={t.form.name} error={problem && t.form.nameProblem[problem]}>
    {#snippet children(field)}
      <input class="control h-12 max-mid:text-16" autocomplete="off" {...field} bind:value={profile.name} />
    {/snippet}
  </Field>
  <Field label={t.form.role}>
    {#snippet children(field)}
      <input class="control h-12 max-mid:text-16" autocomplete="off" {...field} bind:value={profile.role} />
    {/snippet}
  </Field>
  <Field label={t.form.instructions}>
    {#snippet children(field)}
      <textarea class="control min-h-24 resize-y py-3 max-mid:text-16" {...field} bind:value={profile.instructions}></textarea>
    {/snippet}
  </Field>
  <Segmented
    label={t.form.autonomy}
    fill
    options={(['read', 'ask'] as const).map((value) => ({ value, label: t.form.autonomyNames[value] }))}
    bind:value={() => (profile.autonomy === 'read' ? 'read' : 'ask'), (autonomy) => (profile.autonomy = autonomy)}
  />
  <ToolList bind:tools={profile.tools} connectors={[]} />
  <SwitchLine
    name={t.team.delegates}
    help={t.team.delegatesHelp}
    get={() => profile.team.delegates}
    set={(delegates) => (profile.team.delegates = delegates)}
  />
</li>
