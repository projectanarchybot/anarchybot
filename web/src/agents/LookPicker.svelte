<script lang="ts">
  import { SHAPES } from '../lib/agents'
  import type { AgentColor, AgentShape } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import AgentBadge from '../ui/AgentBadge.svelte'
  import ColorPicker from '../ui/ColorPicker.svelte'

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
  <ColorPicker bind:color />
</div>
