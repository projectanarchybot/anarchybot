<script lang="ts">
  import { t } from '../lib/page-texts'
  import Button from '../ui/Button.svelte'
  import type { NoticeTrial } from './trial.svelte'

  let { trial }: { trial: NoticeTrial } = $props()
</script>

<Button look="quiet" class="h-11 flex-none px-2" inert={trial.sending} onclick={() => void trial.send()}>
  {trial.sending ? t.notices.testing : t.notices.test}
</Button>
