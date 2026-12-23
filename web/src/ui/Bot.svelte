<script module lang="ts">
  import type { AgentShape } from '../lib/protocol'
  import type { BotState } from '../lib/state'

  /** The six bodies, drawn in a square of 40. */
  const BODIES: Record<AgentShape, string> = {
    petals:
      'M13.5 6.5A6.5 6.5 0 0 1 26.5 6.5A6.5 6.5 0 0 1 34.61 16.67A6.5 6.5 0 0 1 31.71 29.34A6.5 6.5 0 0 1 20 34.98A6.5 6.5 0 0 1 8.29 29.34A6.5 6.5 0 0 1 5.39 16.67A6.5 6.5 0 0 1 13.5 6.5Z',
    arch: 'M0 20A20 20 0 0 1 40 20V31A9 9 0 0 1 31 40H9A9 9 0 0 1 0 31Z',
    clover: 'M20 3.45A11.7 11.7 0 0 1 36.55 20A11.7 11.7 0 0 1 20 36.55A11.7 11.7 0 0 1 3.45 20A11.7 11.7 0 0 1 20 3.45Z',
    leaf: 'M0 9A9 9 0 0 1 9 0H20A20 20 0 0 1 40 20V31A9 9 0 0 1 31 40H20A20 20 0 0 1 0 20Z',
    shield: 'M9 0H31A9 9 0 0 1 40 9V20A20 20 0 0 1 0 20V9A9 9 0 0 1 9 0Z',
    burst:
      'M15.77 4.23A4.23 4.23 0 0 1 24.23 4.23A4.23 4.23 0 0 1 31.55 8.45A4.23 4.23 0 0 1 35.77 15.77A4.23 4.23 0 0 1 35.77 24.23A4.23 4.23 0 0 1 31.55 31.55A4.23 4.23 0 0 1 24.23 35.77A4.23 4.23 0 0 1 15.77 35.77A4.23 4.23 0 0 1 8.45 31.55A4.23 4.23 0 0 1 4.23 24.23A4.23 4.23 0 0 1 4.23 15.77A4.23 4.23 0 0 1 8.45 8.45A4.23 4.23 0 0 1 15.77 4.23Z',
  }

  /**
   * The two eyes of each state, as one line: a long conversation draws one bot for each message,
   * and each element less is time saved. `width` is of a stroke, and without one the path is filled.
   */
  const EYES: Record<BotState, { d: string; color: string; width?: number; least?: true }> = {
    listening: { d: 'M14.2 17.4v3.6M25.8 17.4v3.6', color: '#fff', width: 3.2 },
    resting: { d: 'M12.3 20.4h3.8M23.9 20.4h3.8', color: '#fff', width: 1.4, least: true },
    thinking: { d: 'M16.4 17.2h0M28 17.2h0', color: '#c9beff', width: 4 },
    working: { d: 'M11.6 19.3h5.2v3.4h-5.2zM23.2 19.3h5.2v3.4h-5.2z', color: '#7fe9bc' },
    waiting: { d: 'M14.2 19.2h0M25.8 19.2h0', color: '#ffb27a', width: 6.4 },
    done: { d: 'M11.6 20a2.6 2.6 0 0 1 5.2 0M23.2 20a2.6 2.6 0 0 1 5.2 0', color: '#9cc5ff', width: 1.6, least: true },
  }
</script>

<script lang="ts">
  import type { Agent } from '../lib/protocol'

  type Props = {
    agent: Pick<Agent, 'shape' | 'color'>
    size?: number
    /** What the eyes say. Without one to say it of, the bot just looks, and nothing of it moves. */
    state?: BotState
    /** The face of the state without its movement, for what is already over. */
    still?: boolean
    /** Only the body, to choose among others, in the colour of the text around it. */
    bare?: boolean
  }
  let { agent, size = 36, state, still = false, bare = false }: Props = $props()

  const eyes = $derived(EYES[state ?? 'listening'])
  // Fine lines are never thinner than a pixel and a half on screen.
  const width = $derived(eyes.least ? Math.max(eyes.width ?? 0, 60 / size) : eyes.width)
</script>

<!-- The state is written beside the drawing wherever it matters, so the drawing stays silent. -->
<span class={['bot', still ? undefined : state]} style:width="{size}px" style:height="{size}px" aria-hidden="true">
  <svg viewBox="0 0 40 40" width={size} height={size}>
    <path d={BODIES[agent.shape]} fill={bare ? 'currentColor' : `var(--${agent.color})`} />
    {#if !bare}
      <rect x="6.8" y="12" width="26.4" height="14.4" rx="7.2" fill="#0b0c0e" />
      <path
        class="eyes"
        d={eyes.d}
        fill={width ? 'none' : eyes.color}
        stroke={width ? eyes.color : undefined}
        stroke-width={width}
        stroke-linecap="round"
      />
    {/if}
  </svg>
</span>

<style>
  .bot {
    display: block;
    flex: none;
  }

  svg {
    display: block;
  }

  /*
   * Only a bot with something to say moves: an animation inside a drawing is painted again at
   * every frame, and a long conversation has one for each message.
   */
  .listening .eyes,
  .waiting .eyes,
  .thinking .eyes,
  .done .eyes {
    transform-box: fill-box;
    transform-origin: center;
    animation: blink 6s infinite;
  }

  /* A drawing that moves is painted apart, so that what is around it is not painted with it. */
  .thinking,
  .working {
    will-change: transform;
  }

  /* Eyes that follow a line while working. */
  .working .eyes {
    animation: read 2.4s ease-in-out infinite alternate;
  }

  @keyframes blink {
    0%,
    94%,
    100% {
      transform: scaleY(1);
    }
    97% {
      transform: scaleY(0.12);
    }
  }

  @keyframes read {
    from {
      transform: translateX(-1.5px);
    }
    to {
      transform: translateX(1.5px);
    }
  }
</style>
