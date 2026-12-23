<script lang="ts">
  import { t } from '../lib/page-texts'
  import type { AutomationPlan, Condition } from '../lib/protocol'
  import { more } from '../ui/moreIcons'
  import Select from '../ui/Select.svelte'
  import Block from './Block.svelte'
  import Word from './Word.svelte'

  type Props = { draft: AutomationPlan }
  let { draft }: Props = $props()

  const words = $derived(t.automations)
  const subject = $derived(draft.with?.subject)

  function removeSubject() {
    const { subject: _, ...rest } = draft.with ?? {}
    if (Object.keys(rest).length > 0) draft.with = rest
    else delete draft.with
  }

  const items = $derived([
    ...(subject === undefined ? [] : [{ name: words.removeFilter(words.fields.subject.name), chosen: removeSubject }]),
    ...(draft.onlyIf ? [{ name: words.removeCondition, chosen: () => void delete draft.onlyIf }] : []),
  ])
</script>

<Block label={words.onlyIf} tone="violet" icon={more.funnel} {items}>
  {#if subject !== undefined}
    <span>{words.fields.subject.lead}</span>
    <Word aria-label={words.fields.subject.name} placeholder={words.fields.subject.any} bind:value={() => subject, (value) => (draft.with = { ...draft.with, subject: value })} />
  {/if}
  {#if draft.onlyIf?.kind === 'sentence'}
    <span>{words.trueThat}</span>
    <Word aria-label={words.condition} placeholder={words.conditionHint} required bind:value={draft.onlyIf.text} />
  {:else if draft.onlyIf}
    {const compare = $derived(draft.onlyIf)}
    <Word aria-label={words.field} required bind:value={compare.field} />
    <Select look="word" aria-label={words.condition} value={compare.op} onchoose={(op) => (compare.op = op as Extract<Condition, { kind: 'compare' }>['op'])}>
      {#each Object.entries(words.compare) as [op, name] (op)}
        <option value={op}>{name}</option>
      {/each}
    </Select>
    <Word aria-label={words.value} required bind:value={compare.value} />
  {/if}
</Block>
