<script lang="ts" generics="Value extends string">
  import Count from './Count.svelte'

  type Props = {
    /** Said by screen readers as the name of the group. */
    label: string
    /** `count`: how many of an option wait for the person. */
    options: { value: Value; label: string; count?: number }[]
    value: Value
    /** Shares the width given to it, instead of taking only what the words need. */
    fill?: boolean
  }
  let { label, options, value = $bindable(), fill = false }: Props = $props()

  const name = $props.id()
</script>

<!-- Radios drawn as one control: the arrows move between them as anywhere else. -->
<div class={['flex gap-0.5 rounded-full bg-field p-1', fill && 'w-full']} role="radiogroup" aria-label={label}>
  {#each options as option (option.value)}
    <label class={['relative flex h-9 items-center justify-center px-4 font-medium max-mid:h-10', fill && 'flex-1']}>
      <input type="radio" class="absolute inset-0 cursor-pointer appearance-none rounded-full" {name} value={option.value} bind:group={value} />
      <span class="pointer-events-none relative flex items-center gap-1.5 whitespace-nowrap">
        {option.label}{#if option.count}<Count value={option.count} />{/if}
      </span>
    </label>
  {/each}
</div>

<style>
  input + span {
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
