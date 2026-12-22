<script lang="ts">
  import { t } from '../lib/page-texts'
  import Button from './Button.svelte'
  import Difference from './Difference.svelte'

  /** Someone changed what is being written: the difference from theirs to mine, and which stays. */
  type Props = { note: string; label: string; theirs: string; mine: string; onkeep: () => void; ontake: () => void }
  let { note, label, theirs, mine, onkeep, ontake }: Props = $props()
</script>

<div class="flex flex-col gap-3" role="alert">
  <p class="rounded-[14px] bg-orange-soft px-4 py-3 text-orange-ink">{note}</p>
  <Difference before={theirs} after={mine} {label} />
  <div class="flex flex-wrap gap-2">
    <Button look="strong" onclick={onkeep}>{t.meanwhile.keepMine}</Button>
    <Button onclick={ontake}>{t.meanwhile.takeTheirs}</Button>
  </div>
</div>
