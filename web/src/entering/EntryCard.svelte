<script lang="ts">
  import type { Snippet } from 'svelte'
  import { narrow } from '../lib/app.svelte'
  import Logo from '../ui/Logo.svelte'

  type Props = { title: string; ask: string; onsubmit: () => void; children: Snippet }
  let { title, ask, onsubmit, children }: Props = $props()
</script>

<!-- What someone who is not in yet sees: one thing asked, in the middle of the page. -->
<main class="flex h-full w-full items-center justify-center overflow-y-auto p-4">
  <form
    class="m-auto flex w-full max-w-120 flex-col gap-7 rounded-[32px] surface p-9 shadow-[0_24px_64px_#0000001a] max-mid:gap-6 max-mid:p-6"
    onsubmit={(event) => {
      event.preventDefault()
      onsubmit()
    }}
  >
    <Logo size={narrow.current ? 52 : 56} />
    <!-- What is asked may change while it is open, and is read aloud then. -->
    <div class="flex flex-col gap-1.5" aria-live="polite">
      <h1 class="text-28 font-semibold">{title}</h1>
      <p class="text-15 text-muted">{ask}</p>
    </div>
    {@render children()}
  </form>
</main>
