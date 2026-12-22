<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { now } from '../lib/clock.svelte'
  import { since } from '../lib/format'
  import type { AnsweredRequest, Approval } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import AgentBadge from '../ui/AgentBadge.svelte'
  import Tag from '../ui/Tag.svelte'

  type Props = { answered: AnsweredRequest[] }
  let { answered }: Props = $props()

  const app = useApp()
  const TONES = { once: 'green', always: 'green', refuse: 'red', expired: 'field' } as const satisfies Record<
    NonNullable<Approval['answer']>,
    string
  >
</script>

<section class="card flex-none gap-1.5! bg-panel!">
  <h2 class="text-15 font-semibold">{t.requestsPage.answered}</h2>
  <ul>
    {#each answered as one (one.approval.id)}
      {const answer = $derived(one.approval.answer ?? 'expired')}
      {const other = $derived(app.otherPerson(one.approval.by))}
      <li class="flex min-h-17 items-center gap-3">
        <AgentBadge agent={app.agent(one.agentId)} />
        <span class="flex min-w-0 flex-1 flex-col">
          <span class="truncate leading-5 font-medium" title={one.approval.target}>{one.approval.target}</span>
          <span class="truncate text-12 text-muted">
            {answer === 'expired' ? t.requestsPage.unanswered : other ? t.requestsPage.byPerson(other) : t.requestsPage.byYou}, {since(one.answeredAt, now())}
          </span>
        </span>
        <Tag tone={TONES[answer]}>{t.answers[answer]}</Tag>
      </li>
    {/each}
  </ul>
</section>
