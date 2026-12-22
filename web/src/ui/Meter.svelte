<script module lang="ts">
  /** The meter fills up once per visit. Coming back to a screen should not play it again. */
  let played = false
</script>

<script lang="ts">
  import { onDestroy } from 'svelte'

  type Props = { value: number; bars?: number }
  let { value, bars = 30 }: Props = $props()

  const animate = !played
  onDestroy(() => (played = true))

  const filled = $derived(Math.round(Math.min(1, Math.max(0, value)) * bars))
</script>

<div class={['meter', animate && 'animate']} aria-hidden="true">
  {#each { length: bars }, index (index)}
    <span class={{ filled: index < filled }} style:--delay="{index * 28}ms"></span>
  {/each}
</div>

<style>
  .meter {
    display: flex;
    gap: 3px;
    height: 22px;
  }

  span {
    flex: 1;
    border-radius: 2px;
    background: var(--line);
  }

  .filled {
    background: var(--blue);
  }

  .animate .filled {
    animation: light-up 120ms ease-out var(--delay) backwards;
  }

  @keyframes light-up {
    from {
      opacity: 0.12;
    }
  }
</style>
