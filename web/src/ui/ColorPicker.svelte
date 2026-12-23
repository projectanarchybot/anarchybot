<script lang="ts">
  import { COLORS } from '../lib/agents'
  import type { AgentColor } from '../lib/protocol'
  import { t } from '../lib/page-texts'

  type Props = { color?: AgentColor; large?: boolean }
  let { color = $bindable(), large = false }: Props = $props()

  const name = $props.id()
</script>

<div class="flex flex-wrap gap-1.5" role="radiogroup" aria-label={t.form.color}>
  {#each COLORS as option (option)}
    <label class="relative flex size-11 items-center justify-center">
      <input type="radio" class="absolute inset-0 cursor-pointer appearance-none rounded-full checked:border-2 checked:border-ink" {name} value={option} aria-label={t.form.colors[option]} bind:group={color} />
      <span class={['pointer-events-none rounded-full', large ? 'size-9' : 'size-8']} style:background="var(--{option})"></span>
    </label>
  {/each}
</div>
