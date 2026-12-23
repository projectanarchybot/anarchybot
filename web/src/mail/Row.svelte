<script lang="ts">
  import type { Snippet } from 'svelte'

  type Props = {
    name: string
    subject: string
    time: string
    chosen?: boolean
    /** Without it, the row only tells. */
    href?: string
    /** After the time: the bot that wrote the reply, or what can be done. */
    end?: Snippet
  }
  let { name, subject, time, chosen = false, href, end }: Props = $props()
</script>

<div class={['relative flex h-18 items-center gap-3.5 rounded-[20px] px-3.5 max-mid:h-17', chosen && 'bg-field']}>
  <span class={['flex size-11 flex-none items-center justify-center rounded-full font-semibold', chosen ? 'bg-panel' : 'bg-field']} aria-hidden="true">
    {[...name][0]?.toLocaleUpperCase()}
  </span>
  <span class="flex min-w-0 flex-1 flex-col">
    <span class="flex items-baseline gap-2">
      <!-- The link covers the whole row, and what can be done stays above it. -->
      {#if href}
        <a class="min-w-0 flex-1 truncate text-15 font-semibold after:absolute after:inset-0 after:rounded-[20px]" {href} aria-current={chosen ? 'true' : undefined}>
          {name}
        </a>
      {:else}
        <span class="min-w-0 flex-1 truncate text-15 font-semibold">{name}</span>
      {/if}
      <span class="flex-none text-13 text-muted">{time}</span>
    </span>
    <span class="truncate text-14 text-muted">{subject}</span>
  </span>
  {#if end}<span class="relative flex flex-none">{@render end()}</span>{/if}
</div>
