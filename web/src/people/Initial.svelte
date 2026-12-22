<script lang="ts">
  const TONES = ['bg-blue-soft text-blue-ink', 'bg-violet-soft text-violet-ink', 'bg-green-soft text-green-ink', 'bg-orange-soft text-orange-ink']

  /** `tone` picks one of the tints, so that neighbours in a list differ. */
  type Props = { name: string; tone: number }
  let { name, tone }: Props = $props()
</script>

<span class="flex size-10 flex-none items-center justify-center rounded-full text-15 font-semibold uppercase {TONES[tone % TONES.length]}" aria-hidden="true">
  {name.slice(0, 1)}
</span>
