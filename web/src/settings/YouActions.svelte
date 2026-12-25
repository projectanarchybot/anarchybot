<script lang="ts">
  import { t } from '../lib/page-texts'
  import Button from '../ui/Button.svelte'

  /** The foot of the window "Você", as written and while its photo is adjusted. */
  type Props = { label: string; busy: boolean; oncancel: () => void; /** Absent sends the form around it. */ onconfirm?: () => void }
  let { label, busy, oncancel, onconfirm }: Props = $props()
</script>

<footer class="flex flex-none justify-end gap-2 border-t border-line px-6 py-4 max-mid:px-5">
  <Button look="quiet" class="h-11 px-4.5" onclick={oncancel}>{t.cancel}</Button>
  <Button look="strong" class="h-11 px-4.5" type={onconfirm ? 'button' : 'submit'} aria-busy={busy} onclick={onconfirm}>{label}</Button>
</footer>
