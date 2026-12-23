<script module lang="ts">
  /** The bars of a sound that is not being measured, as the drawing has them. */
  export const bars = (count: number): number[] => Array.from({ length: count }, (_, at) => Math.abs(Math.sin(at * 0.9) * Math.cos(at * 0.31)))
</script>

<script lang="ts">
  /** `levels` from 0 to 1, one bar each. */
  type Props = { levels: number[]; height: number; class?: string }
  let { levels, height, class: extra }: Props = $props()
</script>

<span class={['flex min-w-0 flex-1 items-center justify-center gap-[3px] overflow-hidden', extra]} style:height="{height}px" aria-hidden="true">
  {#each levels as level, at (at)}
    <span class="w-[3px] flex-none rounded-full bg-current" style:height="{Math.max(5, Math.round(level * height))}px"></span>
  {/each}
</span>
