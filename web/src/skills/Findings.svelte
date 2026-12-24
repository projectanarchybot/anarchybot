<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { latest } from '../lib/latest.svelte'
  import { t } from '../lib/page-texts'
  import type { JoinedSkill, SkillFinding, SkillVerdict, Skills } from '../lib/protocol'
  import Alert from '../ui/Alert.svelte'
  import FindingCard from '../ui/FindingCard.svelte'

  type Props = { overview: Skills; revision: number | undefined }
  let { overview, revision }: Props = $props()

  const app = useApp()
  const answering = new Asking()
  const words = t.skills.tidy

  const found = latest(() => {
    void revision
    return () => app.ask({ type: 'skillFindings' })
  })
  /** The two written as one, shown before anything is kept. */
  let written = $state<{ id: string; skill: JoinedSkill }>()

  const answer = (id: string, verdict: SkillVerdict) => void answering.run(() => app.ask({ type: 'answerSkillFinding', id, answer: verdict }))
  const join = (id: string) => void answering.run(async () => (written = { id, skill: await app.ask({ type: 'joinSkills', id }) }))

  const lines = ({ skillId, otherId }: SkillFinding) =>
    overview.skills.filter((one) => one.id === skillId || one.id === otherId).map((one) => ({ key: one.id, text: one.name, note: one.about }))
</script>

{#if found.failure ?? answering.failure}<Alert>{found.failure ?? answering.failure}</Alert>{/if}

{#each found.value ?? [] as finding (finding.id)}
  {#if written?.id === finding.id}
    {const skill = $derived(written.skill)}
    <FindingCard
      icon="layoutGrid"
      tone="blue"
      title={words.asOne}
      keep={{ label: words.back, run: () => (written = undefined), busy: answering.busy }}
      act={{ label: words.save, run: () => answer(finding.id, { verdict: 'join', ...skill }), busy: answering.busy }}
    >
      <p class="font-semibold [overflow-wrap:anywhere]">{skill.name}</p>
      <p class="text-13 text-muted [overflow-wrap:anywhere]">{skill.about}</p>
      <p class="max-h-60 overflow-y-auto rounded-[18px] bg-field p-3.5 text-15 leading-5.5 whitespace-pre-wrap [overflow-wrap:anywhere]">{skill.text}</p>
    </FindingCard>
  {:else if finding.kind === 'similar'}
    <FindingCard
      icon="layoutGrid"
      tone="blue"
      title={t.about.joinThese}
      lines={lines(finding)}
      keep={{ label: t.about.leave, run: () => answer(finding.id, { verdict: 'keep' }), busy: answering.busy }}
      act={{ label: t.about.join, run: () => join(finding.id), busy: answering.busy }}
    />
  {:else}
    <FindingCard
      icon={finding.kind === 'unused' ? 'clock' : 'users'}
      tone="orange"
      title={finding.kind === 'unused' ? words.unused : words.orphan}
      lines={lines(finding)}
      keep={{ label: words.keep, run: () => answer(finding.id, { verdict: 'keep' }), busy: answering.busy }}
      act={{ label: words.remove, run: () => answer(finding.id, { verdict: 'remove' }), busy: answering.busy }}
    />
  {/if}
{/each}
