<script lang="ts">
  import type { Snippet } from 'svelte'
  import { narrow, wide } from '../lib/app.svelte'
  import { t } from '../lib/page-texts'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Icon from '../ui/Icon.svelte'
  import Logo from '../ui/Logo.svelte'

  type Props = {
    /** What the header says at its end. */
    where: string
    /** How many of the two questions have their bar lit. Absent, there are no bars. */
    lit?: number
    title: string
    note: string
    failure?: string
    children: Snippet
    back?: () => void
    /** The button that goes on. */
    next: { label: string; run: () => void; disabled?: boolean; busy?: boolean }
    /** Other buttons: beside the way back, and before the one that goes on. */
    extra?: Snippet
    end?: Snippet
    /** On a phone the buttons go one under the other, the one that goes on first, with no way back. */
    stacked?: boolean
    /** What is beside, on a screen with room. */
    aside?: Snippet
    /** The first field takes the focus, and not the title. */
    typing?: boolean
    /** On a phone the buttons stay in reach, over what does not fit. */
    pinned?: boolean
  }
  let { where, lit, title, note, failure, children, back, next, extra, end, stacked = false, aside, typing = false, pinned = false }: Props = $props()

  const column = $derived(stacked && narrow.current)
</script>

{#snippet onward()}
  <!-- One beside the others it takes the room left; one under the other it keeps its height. -->
  <Button look="strong" class={['h-12 px-6', !column && 'max-mid:flex-1']} disabled={next.disabled} aria-busy={next.busy} onclick={next.run}>{next.label}</Button>
{/snippet}

<main class="flex h-full w-full gap-3 overflow-y-auto mid:p-3">
  <div class="flex min-h-full w-full flex-col gap-6 px-16 py-11 max-mid:gap-4 max-mid:px-4 max-mid:pt-2.5 max-mid:pb-6 mid:rounded-[24px] mid:surface wide:w-225 wide:flex-none">
    <div class="flex items-center gap-2.5">
      <Logo size={narrow.current ? 32 : 36} /><span class="flex-1 text-18 font-semibold">anarchy</span>
      <span class="text-muted tabular-nums max-mid:text-13">{where}</span>
    </div>
    {#if lit !== undefined}
      <div class="flex gap-1.5" aria-hidden="true">
        {#each [1, 2] as number (number)}<span class={['h-1.5 flex-1 rounded-full', number <= lit ? 'bg-ink' : 'bg-line']}></span>{/each}
      </div>
    {/if}
    <span class="flex-1 max-mid:hidden"></span>
    <div class="flex flex-col gap-1.5">
      <!-- A new step is read from its title on. -->
      <h1 class="text-34 font-semibold text-balance outline-none max-mid:text-28" tabindex="-1" {@attach (heading) => (typing ? undefined : heading.focus())}>{title}</h1>
      <p class="text-16 text-muted max-mid:hidden">{note}</p>
    </div>
    {#if failure}<Alert>{failure}</Alert>{/if}
    {@render children()}
    <span class="flex-1"></span>
    {#if column}
      <div class="flex flex-col gap-1">
        {@render onward()}
        {@render end?.()}
        {@render extra?.()}
      </div>
    {:else}
      <div class={['flex items-center gap-2', pinned && 'max-mid:sticky max-mid:bottom-0 max-mid:bg-window max-mid:py-3']}>
        {#if back}
          {#if narrow.current}
            <Button class="flex size-12 items-center justify-center" aria-label={t.back} onclick={back}><Icon name="chevronLeft" size={22} /></Button>
          {:else}
            <Button class="h-12 px-5" onclick={back}>{t.back}</Button>
          {/if}
        {/if}
        {@render extra?.()}
        <span class="flex-1 max-mid:hidden"></span>
        {@render end?.()}
        {@render onward()}
      </div>
    {/if}
  </div>
  {#if wide.current && aside}
    <div class="flex flex-1 items-center justify-center">{@render aside()}</div>
  {/if}
</main>
