<script lang="ts">
  import type { HTMLSelectAttributes } from 'svelte/elements'
  import Icon from './Icon.svelte'
  import type { IconName } from './icons'
  import { WORD_LOOK } from './wordLook'

  type Props = Omit<HTMLSelectAttributes, 'value' | 'onchange'> & {
    value: string
    /** The list keeps showing `value`: whoever uses it decides whether the choice becomes it. */
    onchoose: (chosen: string) => void
    /** A field of a form, a small rounded choice among other things, one drawn as a button, a word to choose in a sentence, or only its words. */
    look?: 'field' | 'chip' | 'outline' | 'word' | 'bare'
    icon?: IconName
    class?: string
  }
  let { value, onchoose, look = 'field', icon, class: extra, children, ...rest }: Props = $props()
</script>

<!-- The list itself is the system's own: it works with keyboard, screen reader and phone as it is. -->
<span class={['relative inline-flex min-w-0 items-center', extra]}>
  {#if icon}<Icon name={icon} class="pointer-events-none absolute left-4 text-muted" />{/if}
  <select
    class={[
      'appearance-none truncate',
      look === 'field' && 'control h-12 pr-10',
      look === 'chip' && 'field-sizing-content h-9 max-w-full cursor-pointer rounded-full bg-field pr-9 pl-3.5 font-medium max-mid:h-11',
      look === 'outline' && 'field-sizing-content h-11 max-w-full cursor-pointer rounded-full border border-line bg-panel pr-10 pl-4 font-medium',
      look === 'word' && ['field-sizing-content', WORD_LOOK],
      look === 'bare' && 'field-sizing-content h-9 cursor-pointer rounded-full bg-transparent px-2 font-semibold text-ink max-mid:h-11',
      icon && 'pl-11',
    ]}
    {value}
    onchange={(event) => {
      const chosen = event.currentTarget.value
      event.currentTarget.value = value
      onchoose(chosen)
    }}
    {...rest}
  >
    {@render children?.()}
  </select>
  {#if look !== 'bare'}<Icon name={look === 'outline' ? 'chevronsUpDown' : 'chevronDown'} size={16} class="pointer-events-none absolute right-3.5 text-muted" />{/if}
</span>
