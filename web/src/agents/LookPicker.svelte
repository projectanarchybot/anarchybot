<script lang="ts">
  import { COLORS, SHAPES } from '../lib/agents'
  import type { AgentColor, AgentShape } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import AgentBadge from '../ui/AgentBadge.svelte'

  type Props = { shape: AgentShape; color: AgentColor }
  let { shape = $bindable(), color = $bindable() }: Props = $props()
</script>

<!-- What tells the agents apart at a glance. -->
<div class="flex flex-wrap items-center justify-between gap-2">
  <div class="flex gap-1.5" role="radiogroup" aria-label={t.form.shape}>
    {#each SHAPES as option (option)}
      <label class="relative flex">
        <input type="radio" class="peer absolute inset-0 z-10 cursor-pointer appearance-none rounded-[14px]" name="shape" value={option} aria-label={t.form.shapes[option]} bind:group={shape} />
        <AgentBadge agent={{ shape: option, color }} size={44} quiet={option !== shape} />
      </label>
    {/each}
  </div>
  <div class="flex gap-1" role="radiogroup" aria-label={t.form.color}>
    {#each COLORS as option (option)}
      <label class="relative flex size-9 items-center justify-center">
        <input type="radio" class="absolute inset-0 cursor-pointer appearance-none rounded-full checked:border-2 checked:border-ink" name="color" value={option} aria-label={t.form.colors[option]} bind:group={color} />
        <span class="pointer-events-none size-6.5 rounded-full" style:background="var(--{option})"></span>
      </label>
    {/each}
  </div>
</div>
