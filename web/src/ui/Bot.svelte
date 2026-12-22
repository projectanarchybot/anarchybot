<script module lang="ts">
  import type { AgentShape } from '../lib/protocol'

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

  /** The centres of the two eyes in the visor. */
  const EYES = [14.2, 25.8]
</script>

<script lang="ts">
  import type { Agent } from '../lib/protocol'
  import type { BotState } from '../lib/state'

  type Props = {
    agent: Pick<Agent, 'shape' | 'color'>
    size?: number
    /** What the eyes say. Without one to say it of, the bot just looks, and nothing of it moves. */
    state?: BotState
    /** Only the body, to choose among others, in the colour of the text around it. */
    bare?: boolean
  }
  let { agent, size = 36, state, bare = false }: Props = $props()

  // Lines never thinner than a pixel and a half on screen.
  const thinnest = $derived(60 / size)
</script>

<!-- The state is written beside the drawing wherever it matters, so the drawing stays silent. -->
<span class={['bot', state]} style:width="{size}px" style:height="{size}px" aria-hidden="true">
  <svg viewBox="0 0 40 40" width={size} height={size}>
    <path d={BODIES[agent.shape]} fill={bare ? 'currentColor' : `var(--${agent.color})`} />
    {#if !bare}
      <rect x="6.8" y="12" width="26.4" height="14.4" rx="7.2" fill="#0b0c0e" />
      <g class="eyes">
        {#each EYES as x (x)}
          {#if state === 'resting'}
            {const height = $derived(Math.max(thinnest, 1.4))}
            <rect x={x - 2.6} y={20.4 - height / 2} width="5.2" {height} rx={height / 2} fill="#fff" />
          {:else if state === 'thinking'}
            <circle cx={x + 2.2} cy="17.2" r="2" fill="#c9beff" />
          {:else if state === 'working'}
            <rect x={x - 2.6} y="19.3" width="5.2" height="3.4" rx="0.8" fill="#7fe9bc" />
          {:else if state === 'waiting'}
            <circle cx={x} cy="19.2" r="3.2" fill="#ffb27a" />
          {:else if state === 'done'}
            <path d="M{x - 2.6} 20a2.6 2.6 0 0 1 5.2 0" fill="none" stroke="#9cc5ff" stroke-width={Math.max(thinnest, 1.6)} stroke-linecap="round" />
          {:else}
            <rect x={x - 1.6} y="15.8" width="3.2" height="6.8" rx="1.6" fill="#fff" />
          {/if}
        {/each}
      </g>
    {/if}
  </svg>
</span>

<style>
  .bot {
    display: block;
    flex: none;
    /* Nothing of one that is out of sight is drawn or moved. */
    content-visibility: auto;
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
