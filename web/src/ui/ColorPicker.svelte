<script lang="ts" generics="Color extends string">
  import { COLORS } from '../lib/agents'
  import { t } from '../lib/page-texts'
  import Icon from './Icon.svelte'

  type Props = {
    color?: Color
    colors?: readonly Color[]
    large?: boolean
    /** What the variables of the colours begin with, and what each is called. */
    paint?: string
    names?: Record<Color, string>
    /** The one chosen has a ring of the colour of choice and a mark, instead of a dark ring. */
    ticked?: boolean
  }
  let { color = $bindable(), colors = COLORS as readonly string[] as readonly Color[], large = false, paint = '', names = t.form.colors as Record<string, string>, ticked = false }: Props = $props()

  const name = $props.id()
</script>

<div class="flex flex-wrap gap-1.5" role="radiogroup" aria-label={t.form.color}>
  {#each colors as option (option)}
    <label class="relative flex size-11 items-center justify-center">
      <input type="radio" class={['absolute inset-0 cursor-pointer appearance-none rounded-full checked:border-2', ticked ? 'checked:border-blue' : 'checked:border-ink']} {name} value={option} aria-label={names[option]} bind:group={color} />
      <span class={['pointer-events-none flex items-center justify-center rounded-full text-white', large ? 'size-9' : 'size-8']} style:background="var(--{paint}{option})">
        {#if ticked && color === option}<Icon name="check" size={16} />{/if}
      </span>
    </label>
  {/each}
</div>
