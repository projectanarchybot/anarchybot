<script lang="ts">
  import type { Snippet } from 'svelte'

  const TONES = { field: 'bg-field', orange: 'bg-orange-soft text-orange-ink', green: 'bg-green-soft text-green-ink', red: 'bg-red-soft text-red-ink', blue: 'bg-blue-soft text-blue-ink', yellow: 'bg-yellow-soft text-yellow-ink' }

  type Props = { tone?: keyof typeof TONES; tall?: boolean; children: Snippet }
  let { tone = 'field', tall = false, children }: Props = $props()
</script>

<span class={['flex min-w-0 items-center gap-1.5 rounded-full px-2.5 text-12 font-medium tabular-nums', tall ? 'h-7.5' : 'h-6.5', TONES[tone]]}>
  {@render children()}
</span>
