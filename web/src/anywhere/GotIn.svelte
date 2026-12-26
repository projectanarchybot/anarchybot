<script lang="ts">
  import { t } from '../lib/page-texts'
  import { settingsHref } from '../lib/route'
  import { remembered } from '../lib/storage'
  import Button from '../ui/Button.svelte'
  import Pill from '../ui/Pill.svelte'
  import { kindOf } from './device'

  /** Told to who was already in, on any page: the notice also goes to the devices, which may be off. */
  let { gotIn }: { gotIn: { device: string; at: number } } = $props()

  const KEPT = 'gotin'
  /** The one already answered, which the server goes on telling for a while. */
  let seen = $state(remembered.read(KEPT))

  function answer() {
    seen = String(gotIn.at)
    remembered.write(KEPT, seen)
  }
</script>

{#if seen !== String(gotIn.at)}
  <Pill>
    <div class="flex min-w-0 flex-1 flex-col pl-2" role="status">
      <span class="truncate text-14 leading-5 font-semibold text-white">{t.arrival.gotIn(kindOf(gotIn.device))}</span>
      <span class="truncate text-13 text-pill-muted">{t.arrival.gotInNote}</span>
    </div>
    <Button
      look="light"
      class="h-11 px-4"
      onclick={() => {
        answer()
        location.hash = settingsHref('lugar')
      }}>{t.places.see}</Button
    >
    <Button look="light" class="h-11 px-4" onclick={answer}>{t.arrival.mine}</Button>
  </Pill>
{/if}
