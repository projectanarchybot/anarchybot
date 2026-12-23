<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import type { Routine } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import Switch from '../ui/Switch.svelte'

  type Props = { routine: Routine; onturn: (routine: Routine, on: boolean) => void }
  let { routine, onturn }: Props = $props()

  const app = useApp()
</script>

<Switch
  disabled={!app.participates}
  aria-label={t.routinesPage.turn(routine.name)}
  checked={routine.on}
  onchange={(event) => onturn(routine, event.currentTarget.checked)}
/>
