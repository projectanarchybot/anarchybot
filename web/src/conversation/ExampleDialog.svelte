<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import type { Agent, Offered } from '../lib/protocol'
  import { newId } from '../lib/route'
  import { t } from '../lib/page-texts'
  import Ask from '../ui/Ask.svelte'
  import Select from '../ui/Select.svelte'
  import Spinner from '../ui/Spinner.svelte'

  /** Keeps what was asked before an answer as an example of one of the skills of who answered. */
  type Props = { agent: Agent; conversationId: string; request: string; onclose: () => void }
  let { agent, conversationId, request, onclose }: Props = $props()

  const app = useApp()
  const asking = new Asking()

  let skills = $state.raw<Offered['skills']>()
  let skillId = $state('')

  void asking.run(async () => {
    // svelte-ignore state_referenced_locally
    skills = (await app.ask({ type: 'offered', agentIds: [agent.id] })).skills
    skillId = skills[0]?.id ?? ''
  })

  const keep = () =>
    void asking.run(async () => {
      await app.ask({ type: 'keepExample', id: newId(), skillId, conversationId, asked: request })
      onclose()
    })
</script>

<Ask title={t.skills.keepAsExample} {onclose} accept={{ label: t.skills.keepExample, asking, run: skillId ? keep : undefined }}>
  {#if !skills}
    {#if !asking.failure}<span class="self-center"><Spinner /></span>{/if}
  {:else if skills.length === 0}
    <p>{t.skills.noSkillFor(agent.name)}</p>
  {:else}
    <label class="flex flex-col gap-2 font-medium">
      {t.skills.exampleSkill}
      <Select value={skillId} onchoose={(chosen) => (skillId = chosen)}>
        {#each skills as skill (skill.id)}<option value={skill.id}>{skill.name}</option>{/each}
      </Select>
    </label>
    <p class="line-clamp-3 text-13 text-muted [overflow-wrap:anywhere]">{request}</p>
  {/if}
</Ask>
