<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { list } from '../lib/format'
  import type { AgentColor, Skills } from '../lib/protocol'
  import { skillHref } from '../lib/route'
  import { t } from '../lib/page-texts'
  import BadgeStack from '../ui/BadgeStack.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import type { IconSource } from '../ui/icons'
  import { SKILL_ICONS } from './drafts'

  type Props = { overview: Skills; selected?: string }
  let { overview, selected }: Props = $props()

  const app = useApp()

  type Card = { id: string; name: string; about: string; icon: IconSource; tone: AgentColor; agentIds: string[]; note: string; waiting: boolean }

  const cards = $derived<Card[]>([
    ...overview.skills.map(({ id, name, about, icon, color, agentIds, version }) => ({
      id,
      name,
      about,
      icon: SKILL_ICONS[icon],
      tone: color,
      agentIds,
      note: t.skills.version(version),
      waiting: overview.proposals.some((one) => one.skillId === id),
    })),
    // A skill that does not exist yet waits among the others.
    ...overview.proposals
      .filter((one) => one.skillId === undefined)
      .map(({ id, name, about, agentId }) => ({
        id,
        name,
        about,
        icon: SKILL_ICONS.sparkle,
        tone: app.agent(agentId).color,
        agentIds: [agentId],
        note: t.skills.newOne,
        waiting: true,
      })),
  ])
</script>

<ul class="grid grid-cols-[repeat(auto-fill,minmax(250px,1fr))] gap-4">
  {#each cards as card (card.id)}
    {const agents = $derived(app.agentsOf(card.agentIds))}
    <li>
      <a
        href={skillHref(card.id)}
        class={['flex h-full min-h-48 flex-col gap-4 rounded-[22px] border bg-card p-4.5', card.id === selected ? 'border-blue ring-1 ring-blue' : 'border-line']}
        aria-current={card.id === selected ? 'page' : undefined}
      >
        <span class="flex items-center gap-3">
          <IconTile icon={card.icon} tone={card.tone} size={40} />
          <span class="min-w-0 flex-1 text-16 font-semibold [overflow-wrap:anywhere]">{card.name}</span>
          {#if card.waiting}<span class="size-2 flex-none rounded-full bg-orange"><span class="sr-only">{t.skills.waiting}</span></span>{/if}
        </span>
        <span class="text-muted [overflow-wrap:anywhere]">{card.about}</span>
        <span class="mt-auto flex items-center justify-between gap-2">
          <span>
            <BadgeStack {agents} size={26} />
            <span class="sr-only">{list(agents.map((agent) => agent.name))}</span>
          </span>
          <span class="text-13 text-muted">{card.note}</span>
        </span>
      </a>
    </li>
  {/each}
</ul>
