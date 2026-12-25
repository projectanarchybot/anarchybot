<script module lang="ts">
  /** A hill of the garden: a wave across a picture 700 wide and 196 tall. */
  const hill = (base: number, height: number, turns: number, phase: number) =>
    `M0 196${Array.from({ length: 71 }, (_, at) => `L${at * 10} ${(base + Math.sin((at / 70) * Math.PI * 2 * turns + phase) * height).toFixed(1)}`).join('')}L700 196Z`

  const BACK = [
    { d: hill(129.3, 10.35, 1.1, 0.6), fill: '#5DB783' },
    { d: hill(150, 8.05, 1.4, 2.4), fill: '#238A5B' },
  ]
  const FRONT = hill(173, 4.6, 2, 1)

  /** The flowers are bots on stems: where each stands, how tall its stem is and how big it is. */
  const FLOWERS = [
    { shape: 'arch', color: 'orange', x: 12, foot: 27.6, stem: 39, size: 34.5 },
    { shape: 'shield', color: 'pink', x: 33, foot: 25.3, stem: 27.6, size: 28.75 },
    { shape: 'burst', color: 'yellow', x: 55, foot: 25.3, stem: 46, size: 38 },
    { shape: 'clover', color: 'blue', x: 76, foot: 25.3, stem: 27.6, size: 31 },
    { shape: 'petals', color: 'violet', x: 93, foot: 27.6, stem: 41.4, size: 33.4 },
  ] as const

  /** A Monday: each week after it has its own highlight, the same for everybody. */
  const FIRST_WEEK = Date.UTC(2026, 0, 5)
  const WEEK_MS = 7 * 24 * 60 * 60 * 1000

  export const ofTheWeek = <One>(list: One[], now: number): One | undefined => list[Math.floor((now - FIRST_WEEK) / WEEK_MS) % list.length]
</script>

<script lang="ts">
  import type { ReadyCardData } from '../ready/catalogue'
  import { may } from '../ready/may'
  import { r } from '../ready/words'
  import Bot from '../ui/Bot.svelte'
  import Button from '../ui/Button.svelte'
  import Tag from '../ui/Tag.svelte'
  import { s } from './words'

  /** One ready thing of ours, shown large over a picture that stays still. */
  type Props = { card: ReadyCardData; owned: boolean; onsee?: () => void }
  let { card, owned, onsee }: Props = $props()
</script>

<section class="sky relative flex min-h-49 overflow-hidden rounded-[26px] text-white max-mid:min-h-42" aria-label={s.highlight}>
  <div class="absolute inset-0" aria-hidden="true">
    <span class="sun absolute top-13 left-[78%] size-12 -translate-x-1/2 rounded-full"></span>
    <svg class="absolute inset-0 size-full" viewBox="0 0 700 196" preserveAspectRatio="none">
      {#each BACK as wave (wave.fill)}<path d={wave.d} fill={wave.fill} />{/each}
    </svg>
    {#each FLOWERS as flower (flower.color)}
      <span class="absolute -translate-x-1/2" style:left="{flower.x}%" style:bottom="{flower.foot}px" style:width="{flower.size}px" style:height="{flower.stem + flower.size * 0.55}px">
        <span class="absolute bottom-0 left-[46%] w-[8%] rounded-sm bg-[#0e5a3a]" style:height="{flower.stem}px"></span>
        <span class="absolute top-0 left-0"><Bot agent={flower} size={flower.size} state="resting" still /></span>
      </span>
    {/each}
    <svg class="absolute inset-0 size-full" viewBox="0 0 700 196" preserveAspectRatio="none"><path d={FRONT} fill="#2a1e46" /></svg>
    <span class="shade absolute inset-0"></span>
  </div>
  <div class="relative flex w-80 max-w-full flex-col gap-1 px-6 py-5.5 max-mid:px-5 max-mid:py-4">
    <h2 class="text-24 leading-[31px] font-semibold max-mid:text-20">{card.title}</h2>
    <p class="leading-5">{card.detail}</p>
    <p class="text-13">{may(card, r.may)}</p>
    <span class="min-h-2 flex-1"></span>
    <div class="flex">
      {#if owned}
        <Tag tone="green">{r.owned}</Tag>
      {:else if onsee}
        <Button class="h-11 px-5 font-semibold" look="light" aria-label={`${s.see}: ${card.title}`} onclick={onsee}>{s.see}</Button>
      {/if}
    </div>
  </div>
</section>

<style>
  .sky {
    background: linear-gradient(light-dark(#cfe8ff, #16233f), light-dark(#fdf3dc, #2c4a55));
  }

  .sun {
    background: light-dark(#ffc94d, #f3f0e2);
  }

  /* The words are read over the dark side of the picture. */
  .shade {
    background: linear-gradient(90deg, #0e2a22f2 0, #0e2a22e0 30%, #0e2a2299 50%, #0e2a2240 66%, #0e2a2200 82%);
  }
</style>
