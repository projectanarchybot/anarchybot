<script lang="ts">
  import Icon from './Icon.svelte'

  type Props = {
    label: string
    phase: 'idle' | 'busy' | 'done'
    /** Read aloud in place of the label while the answer is on its way, and after. */
    busyLabel: string
    doneLabel: string
    onclick: () => void
    class?: string
  }
  let { label, phase, busyLabel, doneLabel, onclick, class: extra }: Props = $props()

  const spoken = $derived(phase === 'idle' ? undefined : phase === 'busy' ? busyLabel : doneLabel)
</script>

<button
  type="button"
  class={['relative rounded-full', extra]}
  aria-label={spoken}
  aria-disabled={phase !== 'idle'}
  onclick={() => phase === 'idle' && onclick()}
>
  <span class="skin" data-phase={phase}></span>
  <span class={['label', phase !== 'idle' && 'gone']}>{label}</span>
  {#if phase === 'busy'}
    <span class="center text-on-strong"><span class="spinner"></span></span>
  {:else if phase === 'done'}
    <span class="center done text-white"><Icon name="check" size={20} /></span>
  {/if}
</button>

<style>
  /* The button keeps its size: only what is painted shrinks into a circle. */
  .skin {
    position: absolute;
    inset: 0;
    background: var(--strong);
    clip-path: inset(0 round 999px);
    transition:
      clip-path 350ms ease-out,
      background-color 200ms;
  }

  .skin:not([data-phase='idle']) {
    clip-path: inset(0 calc(50% - var(--half, 20px)) round 999px);
  }

  .skin[data-phase='done'] {
    background: var(--green);
  }

  .label {
    position: relative;
    font-weight: 500;
    color: var(--on-strong);
    transition: opacity 150ms;
  }

  .gone {
    opacity: 0;
  }

  .center {
    position: absolute;
    inset: 0;
    display: flex;
    align-items: center;
    justify-content: center;
  }

  .spinner {
    width: 18px;
    height: 18px;
    border: 2px solid currentColor;
    border-right-color: transparent;
    border-radius: 50%;
    animation: turn 750ms linear infinite;
  }

  .done {
    animation: pop 200ms ease-out;
  }

  @keyframes turn {
    to {
      transform: rotate(1turn);
    }
  }

  @keyframes pop {
    from {
      opacity: 0;
      transform: scale(0.8);
    }
  }
</style>
