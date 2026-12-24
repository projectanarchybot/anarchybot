<script lang="ts">
  import Icon from '../ui/Icon.svelte'
  import type { IconSource } from '../ui/icons'

  /** A round button of the island of a call, with its name under it. */
  type Props = { icon: IconSource; label: string; press: () => void; look?: string; pressed?: boolean }
  let { icon, label, press, look = 'bg-pill-field text-white', pressed }: Props = $props()
</script>

<!-- Kept at the top, so that the circles stay in line where a name takes two lines. -->
<button type="button" class="flex w-21 self-start flex-col items-center gap-1.5 max-mid:w-19" aria-pressed={pressed} onclick={press}>
  <!-- Drawn anew when the look changes: kept, a drawing was at times left in the colour it had. -->
  <span class={['flex size-14 items-center justify-center rounded-full max-mid:size-15', look]}>{#key look}<Icon name={icon} size={22} />{/key}</span>
  <span class="text-12 font-medium text-pill-muted">{label}</span>
</button>
