<script lang="ts">
  import type { Snippet } from 'svelte'
  import { t } from '../lib/page-texts'
  import IconButton from '../ui/IconButton.svelte'

  type Props = { title: string; sub: string; back: string; aside?: Snippet; children: Snippet }
  let { title, sub, back, aside, children }: Props = $props()
</script>

<!-- A list of what is inside a conversation or of a bot, headed as a conversation is. -->
<main class="flex h-full min-h-0 min-w-0 flex-1 flex-col mid:overflow-hidden mid:rounded-[24px] mid:surface">
  <header class="flex h-[72px] flex-none items-center gap-2.5 px-6 max-mid:h-15 max-mid:px-3">
    <IconButton icon="chevronLeft" label={t.back} size={44} iconSize={22} href={back} />
    <div class="min-w-0 flex-1">
      <h1 class="truncate text-18 font-semibold max-mid:text-16">{title}</h1>
      <p class="truncate text-13 text-muted">{sub}</p>
    </div>
    {@render aside?.()}
  </header>
  <div class="min-h-0 flex-1 overflow-y-auto">
    <div class="mx-auto flex w-full max-w-[700px] flex-col gap-2 px-4 pt-1.5 pb-4">{@render children()}</div>
  </div>
</main>
