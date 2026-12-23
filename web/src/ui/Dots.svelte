<script lang="ts">
  /** `size` is of one dot: the room between two and how high they rise follow from it. */
  type Props = { size: number; class?: string }
  let { size, class: extra = '' }: Props = $props()
</script>

<!-- Three dots that rise and light one after the other: the sign of an answer on its way. -->
<span class={['dots', extra]} style:--dot="{size}px" aria-hidden="true"><i></i><i></i><i></i></span>

<style>
  .dots {
    display: flex;
    flex: none;
    gap: var(--dot);
  }

  i {
    width: var(--dot);
    height: var(--dot);
    border-radius: 50%;
    background: currentColor;
  }

  /* Still, in three lights, the first one up. */
  i:first-child {
    transform: translateY(calc(var(--dot) * -0.57));
  }

  i:nth-child(2) {
    opacity: 0.7;
  }

  i:nth-child(3) {
    opacity: 0.4;
  }

  @media (prefers-reduced-motion: no-preference) {
    /* A wave of half a turn goes through them, each a fifth of a turn after the one before. */
    i {
      animation: wave 1.4s linear infinite;
    }

    i:nth-child(2) {
      animation-delay: -1.12s;
    }

    i:nth-child(3) {
      animation-delay: -0.84s;
    }
  }

  @keyframes wave {
    0%,
    100% {
      opacity: 1;
      transform: translateY(calc(var(--dot) * -0.76));
    }
    16.7%,
    83.3% {
      opacity: 0.7;
      transform: translateY(calc(var(--dot) * -0.38));
    }
    25%,
    75% {
      opacity: 0.4;
      transform: none;
    }
  }
</style>
