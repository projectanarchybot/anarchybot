<script lang="ts">
  import { untrack } from 'svelte'
  import { MediaQuery } from 'svelte/reactivity'
  import type { BotState } from '../lib/state'

  /**
   * Behind a face of the menu, two see-through copies of a shape, which turn against each other
   * except at rest: the shape of a bot behind it, or a wave behind the person. `shape` is a path of 40 by 40, and
   * `color` a colour of CSS.
   */
  type Props = { shape: string; color: string; state: BotState; freeSince?: number; person?: boolean }
  let { shape, color, state: doing, freeSince: since, person = false }: Props = $props()

  /** How long the blue of one that just ended stays. */
  const ENDED_MS = 2500
  const BREATH_MS = 2000

  const still = new MediaQuery('(prefers-reduced-motion: reduce)')
  let ended = $state(false)
  const moved = $derived(
    ended ? 'done' : doing === 'waiting' ? 'waiting' : doing === 'working' || doing === 'thinking' ? 'working' : 'resting',
  )

  /** The end already marked, at first the one it had when it came on screen: each is marked once, and only when seen happening. */
  let marked = untrack(() => since)
  const freeSince = $derived(since)
  $effect(() => {
    if (doing !== 'done' || freeSince === marked) return
    marked = freeSince
    ended = true
    const over = setTimeout(() => (ended = false), ENDED_MS)
    return () => {
      clearTimeout(over)
      ended = false
    }
  })

  let shadow = $state<HTMLElement>()

  /** The same turn, faster at work: changing its rate keeps each copy where it is. */
  function pace(): void {
    for (const turn of shadow!.getAnimations({ subtree: true })) if (turn instanceof CSSAnimation) turn.updatePlaybackRate(moved === 'working' ? 3 : 1)
  }
  $effect(pace)

  // One that waits for the person also breathes, and finishes the breath before it stops.
  $effect(() => {
    if (moved !== 'waiting' || still.current) return
    const breath = shadow!.animate([{ scale: 1.18 }, { scale: 1.26 }, { scale: 1.18 }], {
      duration: BREATH_MS,
      iterations: Infinity,
      easing: 'ease-in-out',
    })
    return () => breath.effect!.updateTiming({ iterations: Math.ceil(Number(breath.currentTime) / BREATH_MS) || 1 })
  })
</script>

<!-- Behind the face; not drawn while out of view. What turns is a box whose picture never changes. -->
<span class="aura" aria-hidden="true">
  <span class={['shadow', moved, person && 'own']} style:--own={color} bind:this={shadow} onanimationstart={pace}>
    {#each { length: 2 }}
      <span class="turn"><svg viewBox="0 0 40 40"><path d={shape} /></svg></span>
    {/each}
  </span>
</span>

<style>
  .aura {
    position: absolute;
    inset: -5px;
    content-visibility: auto;
    pointer-events: none;
  }

  /* `--grow` is how far the copies reach out of the face, the furthest for the one that breathes. */
  .shadow {
    --grow: 1.15;
    position: absolute;
    inset: 5px;
    scale: var(--grow);
    /* `shadow` is also a utility of Tailwind: its own drew a darker square around each face. */
    box-shadow: none;
    color: var(--own);
    transition:
      scale 1.2s,
      color 1.2s;
  }

  .turn {
    position: absolute;
    inset: 0;
    animation: turn 12s linear infinite;
    will-change: transform;
  }

  .turn + .turn {
    animation-direction: reverse;
  }

  /* Kept where it is: one that turns has the browser draw at every frame for as long as the page is open. */
  .resting .turn {
    animation-play-state: paused;
  }

  /* Cut to a circle that never goes over a name or another bot: cut here, turning changes nothing of it. */
  svg {
    display: block;
    width: 100%;
    height: 100%;
    overflow: visible;
    clip-path: circle(calc(23px / var(--grow)));
    fill: currentcolor;
    opacity: 0.24;
    transition: opacity 0.5s;
  }

  .turn + .turn svg {
    rotate: 23deg;
  }

  /* The wave of the person reaches a little further and reads stronger, being behind a photo. */
  .own {
    --grow: 1.24;
  }

  .own svg {
    opacity: 0.55;
  }

  .working {
    --grow: 1.24;
    color: var(--green);
  }

  .working svg {
    opacity: 0.36;
  }

  .waiting {
    --grow: 1.26;
    scale: 1.18;
    color: var(--orange);
  }

  .waiting svg {
    opacity: 0.42;
  }

  .done {
    --grow: 1.25;
    color: var(--blue);
    transition-duration: 0.5s;
  }

  .done svg {
    opacity: 0.38;
  }

  @media (prefers-reduced-motion: reduce) {
    .done {
      --grow: 1.15;
    }
  }

  @keyframes turn {
    to {
      transform: rotate(360deg);
    }
  }
</style>
