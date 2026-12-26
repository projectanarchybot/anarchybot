<script lang="ts">
  import { t } from '../lib/page-texts'
  import Icon from './Icon.svelte'
  import Spinner from './Spinner.svelte'

  /** The yes to what costs or cannot be undone: a pointer holds it, a key presses it twice. */
  type Props = {
    label: string
    /** Read in the button while it is held: "Pagando…". */
    working: string
    phase: 'idle' | 'busy' | 'done'
    /** Read aloud in place of the label while the answer is on its way, and after. */
    busyLabel: string
    doneLabel: string
    onheld: () => void
    class?: string
  }
  let { label, working, phase, busyLabel, doneLabel, onheld, class: extra }: Props = $props()

  const HOLD_MS = 1000
  /** How long the first press of a key waits for the second. */
  const ARMED_MS = 5000

  const id = $props.id()
  let holding = $state(false)
  let armed = $state(false)
  let timer: ReturnType<typeof setTimeout> | undefined

  function rest() {
    clearTimeout(timer)
    holding = false
    armed = false
  }

  function complete() {
    rest()
    onheld()
  }

  function press(event: PointerEvent) {
    if (phase !== 'idle' || event.button !== 0) return
    rest()
    holding = true
    timer = setTimeout(complete, HOLD_MS)
  }

  // A key, and a screen reader, click without a pointer: they cannot hold, so they press twice.
  function click(event: MouseEvent) {
    if (phase !== 'idle' || (event.detail !== 0 && (event as PointerEvent).pointerType !== '')) return
    if (armed) return complete()
    rest()
    armed = true
    timer = setTimeout(rest, ARMED_MS)
  }

  $effect(() => () => clearTimeout(timer))

  const shown = $derived(holding ? working : armed ? t.hold.again : label)
  // What is written on it is part of its name, whatever it says at the moment.
  const spoken = $derived(phase === 'busy' ? busyLabel : phase === 'done' ? doneLabel : shown === label ? label : `${shown} ${label}`)
</script>

<button
  type="button"
  class={['button relative overflow-hidden rounded-full font-medium', holding && 'holding', phase === 'done' && 'done', extra]}
  aria-label={spoken}
  aria-describedby="{id}-how"
  aria-disabled={phase !== 'idle'}
  onpointerdown={press}
  onpointerup={rest}
  onpointerleave={() => holding && rest()}
  onpointercancel={rest}
  onblur={rest}
  oncontextmenu={(event) => event.preventDefault()}
  onkeydown={(event) => event.repeat && event.preventDefault()}
  onclick={click}
>
  {#if holding}<span class="fill" aria-hidden="true"></span>{/if}
  <!-- Never narrower than at rest: shrinking, it would slip from under the pointer and let go of itself. -->
  <span class="said relative grid place-items-center px-4" data-label={label}>
    <span class="flex">
      {#if phase === 'busy'}<Spinner size={18} />{:else if phase === 'done'}<Icon name="check" size={20} />{:else}{shown}{/if}
    </span>
  </span>
</button>
<span class="sr-only" id="{id}-how">{t.hold.how}</span>
<span class="sr-only" role="status">{holding ? t.hold.keep : armed ? t.hold.again : ''}</span>

<style>
  .button {
    background: var(--strong);
    color: var(--on-strong);
    touch-action: none;
    user-select: none;
    -webkit-touch-callout: none;
  }

  .holding {
    background: var(--field);
    color: var(--ink);
  }

  .done {
    background: var(--green);
    color: white;
  }

  .said::before {
    content: attr(data-label);
    visibility: hidden;
  }

  .said::before,
  .said > span {
    grid-area: 1 / 1;
  }

  .fill {
    position: absolute;
    inset-block: 0;
    left: 0;
    background: var(--blue-soft);
    animation: fill 1s linear forwards;
  }

  @keyframes fill {
    from {
      width: 0;
    }

    to {
      width: 100%;
    }
  }
</style>
