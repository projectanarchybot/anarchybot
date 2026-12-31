<script lang="ts">
  /** The shape of what comes, in the place it will take. */
  type Props = { rows?: number }
  let { rows = 3 }: Props = $props()

  /** What arrives sooner than this is never preceded by a flash. */
  const BLINK_MS = 200
  let long = $state(false)
  $effect(() => {
    const wait = setTimeout(() => (long = true), BLINK_MS)
    return () => clearTimeout(wait)
  })
</script>

{#if long}
  <!-- It moves only where the person did not ask for less movement, as every animation here. -->
  <div class="flex animate-pulse flex-col gap-5 px-8 py-7 max-mid:gap-4 max-mid:px-4 max-mid:py-3" data-coming aria-hidden="true">
    <span class="h-10 w-2/5 rounded-full bg-field"></span>
    {#each { length: rows } as _, at (at)}
      <span class="flex items-center gap-3">
        <span class="size-10 flex-none rounded-full bg-field"></span>
        <span class="flex min-w-0 flex-1 flex-col gap-2">
          <span class="h-3.5 w-1/2 rounded-full bg-field"></span>
          <span class="h-3 w-3/4 rounded-full bg-field"></span>
        </span>
      </span>
    {/each}
  </div>
{/if}
