<script lang="ts">
  import { thrown } from './shapes'

  /** `n` of them over the frame of `w` by `h`, none above `from`, where the top of the menu is read. */
  type Props = { w: number; h: number; n: number; u: number; from?: number }
  let { w, h, n, u, from = 0 }: Props = $props()

  const stars = $derived(
    Array.from({ length: n }, (_, i) => ({
      x: thrown(Math.sin(i * 91.7 + 3) * 43758.5) * w,
      y: thrown(Math.sin(i * 47.3 + 9) * 24634.6) * h,
      r: (0.8 + (i % 3) * 0.5) * u,
      opacity: 0.45 + (i % 4) * 0.15,
    })).filter((star) => star.y >= from),
  )
</script>

{#each stars as star, i (i)}
  <circle cx={star.x} cy={star.y} r={star.r} fill="#fff" opacity={star.opacity} />
{/each}
