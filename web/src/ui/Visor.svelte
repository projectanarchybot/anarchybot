<script lang="ts">
  import Dots from './Dots.svelte'

  /** `small`: beside a sentence that says what is being done. */
  type Props = { small?: boolean }
  let { small = false }: Props = $props()
</script>

<!-- The black of the faces in both themes, with the thin edge of the pill of who works. -->
<span
  class={['visor flex flex-none items-center justify-center self-start rounded-full text-white', small ? 'h-[22px] w-11' : 'h-8 w-16']}
  aria-hidden="true"
>
  <Dots size={small ? 4.6 : 6.7} />
</span>

<style>
  .visor {
    background: #0b0c0e;
    box-shadow: inset 0 0 0 1px var(--pill-line);
  }
</style>
