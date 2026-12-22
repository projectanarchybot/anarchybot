<script lang="ts">
  import { SHAPES } from '../lib/agents'
  import type { AgentColor, AgentShape } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import Bot from '../ui/Bot.svelte'
  import ColorPicker from '../ui/ColorPicker.svelte'

  type Props = { shape: AgentShape; color: AgentColor }
  let { shape = $bindable(), color = $bindable() }: Props = $props()
</script>

<!-- What tells the agents apart at a glance. -->
<div class="flex flex-col items-center gap-4.5">
  <div class="flex flex-wrap justify-center gap-2.5 max-mid:gap-0" role="radiogroup" aria-label={t.form.shape}>
    {#each SHAPES as option (option)}
      <label class="relative flex">
        <input type="radio" class="peer absolute inset-0 z-10 cursor-pointer appearance-none rounded-2xl" name="shape" value={option} aria-label={t.form.shapes[option]} bind:group={shape} />
        <span class="flex size-12 items-center justify-center rounded-2xl text-outline peer-checked:border-2 peer-checked:border-ink peer-checked:bg-card peer-focus-visible:outline-2 peer-focus-visible:outline-blue">
          <Bot agent={{ shape: option, color }} size={30} bare={option !== shape} />
        </span>
      </label>
    {/each}
  </div>
  <ColorPicker bind:color />
</div>
