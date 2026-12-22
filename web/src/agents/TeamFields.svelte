<script lang="ts">
  import { DEEPEST, type Agent, type Teamwork } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import AgentBadge from '../ui/AgentBadge.svelte'
  import Select from '../ui/Select.svelte'
  import SwitchLine from '../ui/SwitchLine.svelte'

  /** `others` are the agents it could ask. */
  type Props = { team: Teamwork; others: Agent[]; onchange: (team: Teamwork) => void }
  let { team, others, onchange }: Props = $props()

  const id = $props.id()
  const called = $derived(team.calls.length === 0 ? others.map((other) => other.id) : team.calls)

  function call(agentId: string, on: boolean) {
    const next = on ? [...called, agentId] : called.filter((other) => other !== agentId)
    // None chosen means anyone, so taking the last one out stops it from asking.
    if (!others.some((other) => next.includes(other.id))) return onchange({ ...team, delegates: false, calls: [] })
    onchange({ ...team, calls: others.every((other) => next.includes(other.id)) ? [] : next })
  }
</script>

<SwitchLine
  name={t.team.delegates}
  help={others.length === 0 ? t.team.alone : t.team.delegatesHelp}
  disabled={others.length === 0 && !team.delegates}
  get={() => team.delegates}
  set={(delegates) => onchange({ ...team, delegates })}
/>
{#if team.delegates && others.length > 0}
  <div class="flex flex-col gap-1 border-t border-line pt-3">
    <h4 class="font-medium" id="{id}-calls">{t.team.canCall}</h4>
    <ul aria-labelledby="{id}-calls">
      {#each others as other (other.id)}
        <li>
          <SwitchLine name={other.name} get={() => called.includes(other.id)} set={(on) => call(other.id, on)}>
            {#snippet lead()}<AgentBadge agent={other} size={32} />{/snippet}
          </SwitchLine>
        </li>
      {/each}
    </ul>
  </div>
  <div class="flex flex-col gap-2">
    <label class="font-medium" for="{id}-depth">{t.team.depth}</label>
    <Select id="{id}-depth" value={String(team.depth)} onchoose={(depth) => onchange({ ...team, depth: Number(depth) })}>
      {#each { length: DEEPEST }, index (index)}
        <option value={String(index + 1)}>{t.team.upTo(index + 1)}</option>
      {/each}
    </Select>
    <p class="text-13 text-muted">{t.team.depthHelp}</p>
  </div>
  <div class="flex flex-col gap-2">
    <label class="font-medium" for="{id}-fallback">{t.team.fallback}</label>
    <Select id="{id}-fallback" value={team.fallback ?? ''} onchoose={(fallback) => onchange({ ...team, fallback: fallback || undefined })}>
      <option value="">{t.team.nobody}</option>
      {#each others as other (other.id)}<option value={other.id}>{other.name}</option>{/each}
    </Select>
    <p class="text-13 text-muted">{t.team.fallbackHelp}</p>
  </div>
{/if}
