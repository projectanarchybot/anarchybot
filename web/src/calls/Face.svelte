<script lang="ts">
  import { MediaQuery } from 'svelte/reactivity'
  import { narrow } from '../lib/app.svelte'
  import type { Agent } from '../lib/protocol'
  import Bot from '../ui/Bot.svelte'
  import type { CallSession } from './session.svelte'

  /** `width` where other things share the screen with it, as in a meeting. */
  type Props = { agent: Agent; call: Pick<CallSession, 'state' | 'muted' | 'heardLevel' | 'spokenLevel'>; width?: number }
  let { agent, call, width }: Props = $props()

  const still = new MediaQuery('(prefers-reduced-motion: reduce)')
  // A screen not as tall as the drawing's has no room for the whole face over what is said.
  const low = new MediaQuery('(max-height: 820px)')
  const speaking = $derived(call.state === 'speaking')
  const size = $derived(width ?? (narrow.current ? 320 : low.current ? 360 : 440))
  /** The echoes of the shape, each with its share of the face and how strong it is. */
  const echoes = $derived(
    speaking
      ? [
          [0.98, 0.09],
          [0.8, 0.14],
          [0.62, 0.22],
        ]
      : [
          [0.6, 0.14],
          [0.53, 0.22],
        ],
  )
  let level = $state(0)

  // Drawn 15 times a second while the bot speaks, 4 while it listens, and never where nobody would see.
  $effect(() => {
    level = 0
    if (still.current || call.muted || call.state === 'onHold') return
    const talking = speaking
    const clock = setInterval(
      () => {
        if (document.visibilityState === 'visible') level = talking ? call.spokenLevel : call.heardLevel
      },
      talking ? 66 : 250,
    )
    return () => clearInterval(clock)
  })
</script>

<!-- The state is written beside it, so the drawing stays silent. -->
<div class="relative flex flex-none items-center justify-center" style:width="{size}px" style:height="{size}px" aria-hidden="true">
  {#each echoes as [share, opacity], index (index)}
    <span
      class="absolute transition-transform duration-75"
      style:color="var(--{agent.color})"
      style:opacity
      style:transform="scale({1 + level * 0.08 * (echoes.length - index)})"
    >
      <Bot {agent} size={Math.round(size * share!)} bare />
    </span>
  {/each}
  <span class="relative"><Bot {agent} size={Math.round(size * 0.46)} state={call.state === 'thinking' ? 'thinking' : 'listening'} /></span>
</div>
