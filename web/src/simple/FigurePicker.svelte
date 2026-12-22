<script lang="ts">
  import { FIGURES } from '../lib/agents'
  import type { AgentColor, AgentShape } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import AgentBadge from '../ui/AgentBadge.svelte'

  type Props = { shape: AgentShape; color: AgentColor; size?: number }
  let { shape = $bindable(), color = $bindable(), size = 52 }: Props = $props()

  const group = $props.id()
</script>

<fieldset class="flex flex-col gap-2">
  <legend class="mb-2 font-medium">{t.persona.figure}</legend>
  <div class="flex flex-wrap gap-1">
    {#each FIGURES as figure, index (figure.shape)}
      <label class="relative flex size-16 items-center justify-center rounded-[22px] has-checked:outline-2 has-checked:-outline-offset-2 has-checked:outline-blue">
        <input
          type="radio"
          class="absolute inset-0 cursor-pointer appearance-none rounded-[22px]"
          name={group}
          aria-label={t.persona.figureName(index + 1)}
          checked={figure.shape === shape}
          onchange={() => ({ shape, color } = figure)}
        />
        <AgentBadge agent={figure} {size} />
      </label>
    {/each}
  </div>
</fieldset>
