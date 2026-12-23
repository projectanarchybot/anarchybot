<script lang="ts">
  import { SHAPES } from '../lib/agents'
  import type { AgentColor, AgentShape } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import Bot from '../ui/Bot.svelte'
  import ColorPicker from '../ui/ColorPicker.svelte'

  /** Without them nothing is chosen yet. `inline` puts shapes and colours in one row. */
  type Props = { shape?: AgentShape; color?: AgentColor; inline?: boolean }
  let { shape = $bindable(), color = $bindable(), inline = false }: Props = $props()
</script>

<!-- What tells the agents apart at a glance. -->
<div class={inline ? 'flex flex-wrap items-center justify-between gap-2.5' : 'flex flex-col items-center gap-4.5'}>
  <div class="flex flex-wrap justify-center gap-2.5 max-mid:gap-0" role="radiogroup" aria-label={t.form.shape}>
    {#each SHAPES as option (option)}
      <label class="relative flex">
        <input type="radio" class="peer absolute inset-0 z-10 cursor-pointer appearance-none rounded-2xl" name="shape" value={option} aria-label={t.form.shapes[option]} bind:group={shape} />
        <span class={['flex items-center justify-center text-outline peer-checked:border-2 peer-checked:border-ink peer-checked:bg-card peer-focus-visible:outline-2 peer-focus-visible:outline-blue', inline ? 'size-14 rounded-[18px] border border-line' : 'size-12 rounded-2xl']}>
          <Bot agent={{ shape: option, color: color ?? 'blue' }} size={inline ? 34 : 30} bare={option !== shape || color === undefined} />
        </span>
      </label>
    {/each}
  </div>
  <ColorPicker bind:color large={inline} />
</div>
