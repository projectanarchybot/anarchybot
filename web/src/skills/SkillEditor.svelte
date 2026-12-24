<script lang="ts">
  import { untrack } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import { latest } from '../lib/latest.svelte'
  import type { Skill, Skills } from '../lib/protocol'
  import { NEW_SKILL_ID, newId, skillHref, SKILLS } from '../lib/route'
  import { t } from '../lib/page-texts'
  import Alert from '../ui/Alert.svelte'
  import { draftOf, emptyDraft, fieldsOf } from './drafts'
  import SkillForm from './SkillForm.svelte'

  /** `id` is a skill, the suggestion of a new one, or `NEW_SKILL_ID`. `change` writes a suggestion in. */
  type Props = { overview: Skills; id: string; change: boolean }
  let { overview, id, change }: Props = $props()

  const app = useApp()

  const exists = $derived(overview.skills.some((one) => one.id === id))
  const loaded = latest(() => (exists ? () => app.ask({ type: 'skill', id }) : undefined))

  /** What the form starts from, taken once: what changes on the server meanwhile is found out on saving. */
  function start(skill: Skill | undefined) {
    const proposal = change ? overview.proposals.find((one) => (one.skillId ?? one.id) === id) : undefined
    const color = proposal ? app.agent(proposal.agentId).color : 'blue'
    const suggested = proposal && draftOf(proposal, skill, color, newId())
    const saved = skill ? fieldsOf(skill) : (suggested ?? (id === NEW_SKILL_ID ? emptyDraft(newId(), color) : undefined))
    return saved && { saved, draft: suggested, answers: proposal?.id }
  }
</script>

{#snippet form(skill: Skill | undefined)}
  {const first = untrack(() => start(skill))}
  {#if first}
    <SkillForm
      {first}
      answers={first.answers}
      files={skill?.files ?? []}
      open={id !== NEW_SKILL_ID && !change}
      onsaved={(saved) => location.replace(skillHref(saved))}
      oncancel={() => (location.hash = id === NEW_SKILL_ID ? SKILLS : skillHref(id))}
    />
  {:else}
    <main class="flex-1 p-6 mid:rounded-[24px] mid:surface"><Alert>{t.skills.missing}</Alert></main>
  {/if}
{/snippet}

{#if !exists}
  {@render form(undefined)}
{:else if loaded.value}
  {#key loaded.value.id}{@render form(loaded.value)}{/key}
{:else if loaded.failure}
  <main class="flex-1 p-6 mid:rounded-[24px] mid:surface"><Alert>{loaded.failure}</Alert></main>
{/if}
