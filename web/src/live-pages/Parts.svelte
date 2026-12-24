<script lang="ts">
  import { t } from '../lib/page-texts'
  import type { BlockBody } from '../lib/protocol'
  import Segments from '../ui/Segments.svelte'

  type Props = { body: Extract<BlockBody, { kind: 'progress' }> }
  let { body }: Props = $props()

  const BARS = 24
  const TONES = ['bg-blue', 'bg-green', 'bg-orange']
</script>

<!-- How far each got, said in numbers beside the bars that show it. -->
<h2 class="flex min-h-8 items-center text-16 font-semibold">{body.title}</h2>
<ul class="flex flex-col gap-3">
  {#each body.items as item, at (at)}
    <li class="flex flex-col gap-2">
      <p class="flex items-center gap-2">
        <span class="min-w-0 flex-1 truncate font-medium">{item.label}</span>
        <span class="text-13 text-muted">{t.teams.of(item.done, item.of)}</span>
      </p>
      <Segments lit={Array.from({ length: BARS }, (_, bar) => bar < Math.round((BARS * item.done) / item.of))} tone={TONES[at % TONES.length]} height="h-3.5" />
    </li>
  {/each}
</ul>
