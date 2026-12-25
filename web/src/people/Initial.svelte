<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import Face from '../ui/Face.svelte'

  const TONES = ['bg-blue-soft text-blue-ink', 'bg-violet-soft text-violet-ink', 'bg-green-soft text-green-ink', 'bg-orange-soft text-orange-ink']

  /** `tone` picks one of the tints, so that neighbours in a list differ. `person` is who is in: with a photo or a colour of their own they are drawn by it. */
  type Props = { name: string; tone: number; person?: string }
  let { name, tone, person }: Props = $props()

  const app = useApp()
  const face = $derived(person === undefined ? undefined : app.faceOf(person))
  const src = $derived(face && app.faceAddress(face))
</script>

{#if src || face?.color}
  <Face {name} color={face?.color} {src} size={40} />
{:else}
  <span class="flex size-10 flex-none items-center justify-center rounded-full text-15 font-semibold uppercase {TONES[tone % TONES.length]}" aria-hidden="true">
    {name.slice(0, 1)}
  </span>
{/if}
