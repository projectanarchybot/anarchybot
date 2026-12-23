<script lang="ts" generics="Value extends string">
  type Props = {
    /** Said by screen readers as the name of the group. */
    label: string
    options: { value: Value; label: string }[]
    value: Value
    /** Shares the width given to it, instead of taking only what the words need. */
    fill?: boolean
    /** Four choices that fill the width go two by two where it is narrow. */
    wraps?: boolean
  }
  let { label, options, value = $bindable(), fill = false, wraps = false }: Props = $props()

  const name = $props.id()
</script>

<!-- Radios drawn as one control: the arrows move between them as anywhere else. -->
<div class={wraps ? '@container w-full' : 'contents'}>
  <div class={['flex gap-0.5 rounded-full bg-field p-1', fill && 'w-full', wraps && '@max-[30rem]:grid @max-[30rem]:grid-cols-2 @max-[30rem]:rounded-[22px]']} role="radiogroup" aria-label={label}>
    {#each options as option (option.value)}
      <label class={['relative flex h-9 items-center justify-center px-4 font-medium max-mid:h-10', fill && 'flex-1', wraps && '@max-[30rem]:px-2']}>
        <input type="radio" class="absolute inset-0 cursor-pointer appearance-none rounded-full" {name} value={option.value} bind:group={value} />
        <span class="pointer-events-none relative whitespace-nowrap">{option.label}</span>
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
