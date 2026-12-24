<script lang="ts">
  import { t } from '../lib/page-texts'
  import Confirm from '../ui/Confirm.svelte'

  /** Asks before a bot is removed. */
  let { name, onconfirm, oncancel }: { name: string; onconfirm: () => void; oncancel: () => void } = $props()
</script>

<Confirm icon="trash" title={t.form.removeTitle(name)} text={t.form.removeText} confirmLabel={t.form.removeConfirm(name)} {onconfirm} {oncancel} />
