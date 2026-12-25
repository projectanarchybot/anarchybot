<script lang="ts">
  import { effortName, effortsOf, MODES } from '../lib/page-agents'
  import { t } from '../lib/page-texts'
  import type { ModelOffer } from '../lib/protocol'
  import SwitchLine from '../ui/SwitchLine.svelte'

  /** How hard the model is asked to work: bars that grow with the level, and the ways above them. */
  type Props = { offer: ModelOffer; level?: string; disabled: boolean; onpick: (level: string) => void }
  let { offer, level, disabled, onpick }: Props = $props()

  const name = $props.id()
  const efforts = $derived(effortsOf(offer))
  /** While a way of working is on, the ruler shows the level it works at. */
  const base = $derived(level === undefined ? undefined : (MODES[level] ?? level))
  const at = $derived(base === undefined ? -1 : efforts.levels.indexOf(base))
  const says = $derived(
    [base && t.inside.effortSays[base], base === offer.defaultEffort && t.inside.effortDefault(offer.name)].filter(Boolean).join(' '),
  )

  /** The bars go from 12 to 44 pixels, however many there are. */
  const height = (index: number): number => 12 + (efforts.levels.length > 1 ? (index * 32) / (efforts.levels.length - 1) : 32)
</script>

<h3 class="px-3 pt-3 pb-1.5 text-13 font-medium text-muted">{t.inside.effort}</h3>
<div class="flex h-17.5 items-end gap-1 px-2" role="radiogroup" aria-label={t.inside.effort}>
  {#each efforts.levels as one, index (one)}
    <label class="relative flex h-full min-w-0 flex-1 flex-col items-center justify-end gap-2">
      <!-- Picked by a click, which a radio already marked gets too: that is how a way of working is left. -->
      <input
        type="radio"
        class="absolute inset-0 cursor-pointer appearance-none rounded-lg disabled:cursor-default"
        {name}
        value={one}
        checked={one === base}
        {disabled}
        onclick={() => one !== level && onpick(one)}
      />
      <span class={['pointer-events-none w-full rounded-[7px]', index <= at ? 'bg-blue' : 'bg-line']} style:height="{height(index)}px"></span>
      <span class={['pointer-events-none max-w-full truncate text-13', one === base ? 'font-semibold' : 'text-muted']}>{effortName(one)}</span>
    </label>
  {/each}
</div>
{#if says}<p class="px-3 pt-1.5 pb-1 text-13 text-muted">{says}</p>{/if}
{#each efforts.modes as mode (mode)}
  <SwitchLine
    costly
    {disabled}
    name={effortName(mode)}
    help={mode === 'persistent' && level === mode ? t.inside.persistentOn : t.inside.modeSays[mode]}
    get={() => level === mode}
    set={(on) => onpick(on ? mode : MODES[mode]!)}
  />
{/each}
