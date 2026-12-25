<script lang="ts">
  import { untrack, type Snippet } from 'svelte'
  import { MediaQuery } from 'svelte/reactivity'
  import type { Agent } from '../lib/protocol'
  import type { BotState } from '../lib/state'
  import { BODIES } from '../ui/Bot.svelte'

  /** Behind a bot of the menu, two see-through copies of its shape that turn against each other. */
  type Props = { agent: Pick<Agent, 'shape' | 'color' | 'freeSince'>; state: BotState; children: Snippet }
  let { agent, state: doing, children }: Props = $props()

  /** How long the blue of one that just ended stays. */
  const ENDED_MS = 2500
  const BREATH_MS = 2000

  const still = new MediaQuery('(prefers-reduced-motion: reduce)')
  let ended = $state(false)
  const moved = $derived(
    ended ? 'done' : doing === 'waiting' ? 'waiting' : doing === 'working' || doing === 'thinking' ? 'working' : 'resting',
  )

  /** The end already marked, at first the one it had when it came on screen: each is marked once, and only when seen happening. */
  let marked = untrack(() => agent.freeSince)
  const freeSince = $derived(agent.freeSince)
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
    const breath = shadow!.animate([{ transform: 'scale(1)' }, { transform: 'scale(1.068)' }, { transform: 'scale(1)' }], {
      duration: BREATH_MS,
      iterations: Infinity,
      easing: 'ease-in-out',
    })
    return () => breath.effect!.updateTiming({ iterations: Math.ceil(Number(breath.currentTime) / BREATH_MS) || 1 })
  })
</script>

<span class="relative flex flex-none">
  <!-- Cut to a circle, so that it never goes over a name or another bot; not drawn while out of view. -->
  <span class="aura" aria-hidden="true">
    <span class="shadow {moved}" style:--own="var(--{agent.color})" bind:this={shadow} onanimationstart={pace}>
      {#each { length: 2 }}
        <svg viewBox="0 0 40 40"><path d={BODIES[agent.shape]} /></svg>
      {/each}
    </span>
  </span>
  <span class="relative flex">{@render children()}</span>
</span>

<style>
  .aura {
    position: absolute;
    inset: -5px;
    overflow: clip;
    border-radius: 50%;
    content-visibility: auto;
    pointer-events: none;
  }

  .shadow {
    position: absolute;
    inset: 5px;
    scale: 1.15;
    color: var(--own);
    transition:
      scale 1.2s,
      color 1.2s;
  }

  svg {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    overflow: visible;
    fill: currentcolor;
    opacity: 0.24;
    transition: opacity 0.5s;
    animation: turn 12s linear infinite;
    will-change: transform;
  }

  svg + svg {
    rotate: 23deg;
    animation-direction: reverse;
  }

  .working {
    scale: 1.24;
    color: var(--green);
  }

  .working svg {
    opacity: 0.36;
  }

  .waiting {
    scale: 1.18;
    color: var(--orange);
  }

  .waiting svg {
    opacity: 0.42;
  }

  .done {
    scale: 1.25;
    color: var(--blue);
    transition-duration: 0.5s;
  }

  .done svg {
    opacity: 0.38;
  }

  @media (prefers-reduced-motion: reduce) {
    .done {
      scale: 1.15;
    }
  }

  @keyframes turn {
    to {
      transform: rotate(360deg);
    }
  }
</style>
