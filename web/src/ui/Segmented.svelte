<script lang="ts" generics="Value extends string">
  import type { Snippet } from 'svelte'

  type Props = {
    /** Said by screen readers as the name of the group. */
    label: string
    options: { value: Value; label: string }[]
    /** Drawn before the words of each choice. */
    lead?: Snippet<[Value]>
    value: Value
    /** Shares the width given to it, instead of taking only what the words need. */
    fill?: boolean
    /** Choices whose words barely fit the width given get less room at their sides. */
    tight?: boolean
    /** Choices that fill the width go two by two where it is narrow, or one under the other when odd. */
    wraps?: boolean
  }
  let { label, options, lead, value = $bindable(), fill = false, tight = false, wraps = false }: Props = $props()

  const name = $props.id()
</script>

<!-- Radios drawn as one control: the arrows move between them as anywhere else. -->
<div class={wraps ? '@container w-full' : 'contents'}>
  <div class={['flex gap-0.5 rounded-full bg-field p-1', fill && 'w-full', wraps && ['@max-[30rem]:grid @max-[30rem]:rounded-[22px]', options.length % 2 === 0 && '@max-[30rem]:grid-cols-2']]} role="radiogroup" aria-label={label}>
    {#each options as option (option.value)}
      <label class={['relative flex h-9 items-center justify-center font-medium max-mid:h-10', tight ? 'px-2' : 'px-4', fill && 'flex-1', wraps && '@max-[30rem]:px-2']}>
        <input type="radio" class="absolute inset-0 cursor-pointer appearance-none rounded-full" {name} value={option.value} bind:group={value} />
        <span class="pointer-events-none relative flex items-center gap-2 whitespace-nowrap">{@render lead?.(option.value)}{option.label}</span>
      </label>
    {/each}
  </div>
</div>

<style>
  span {
    color: var(--muted);
  }

  input:checked {
    background: var(--thumb);
    box-shadow: 0 1px 3px #0000001f;
  }

  input:checked + span {
    color: var(--ink);
  }
</style>
