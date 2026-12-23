<script lang="ts">
  import type { Agent } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import Bot from './Bot.svelte'
  import Button from './Button.svelte'

  type Example = { key: string; agent: Pick<Agent, 'shape' | 'color'>; name: string; detail: string }
  type Props = { label: string; examples: Example[]; onuse: (key: string) => void }
  let { label, examples, onuse }: Props = $props()
</script>

<!-- Ready ones to begin from, each with who would do it. -->
<div class="@container">
  <ul class="grid gap-3 @min-[560px]:grid-cols-2 @min-[860px]:grid-cols-3" aria-label={label}>
    {#each examples as example (example.key)}
      <li class="flex min-h-18 min-w-0 items-center gap-3 rounded-[22px] bg-field px-3.5">
        <Bot agent={example.agent} size={40} state="listening" still />
        <span class="flex min-w-0 flex-1 flex-col">
          <span class="truncate leading-[19px] font-semibold">{example.name}</span>
          <span class="truncate text-13 text-muted">{example.detail}</span>
        </span>
        <Button class="h-10 px-4" aria-label={t.useNamed(example.name)} onclick={() => onuse(example.key)}>{t.use}</Button>
      </li>
    {/each}
  </ul>
</div>
