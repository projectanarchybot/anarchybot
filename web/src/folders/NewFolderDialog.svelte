<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { t } from '../lib/page-texts'
  import { newId } from '../lib/route'
  import NameDialog from '../ui/NameDialog.svelte'

  type Props = { projectId: string; onclose: () => void }
  let { projectId, onclose }: Props = $props()

  const app = useApp()

  function make(name: string) {
    onclose()
    // A refusal is already logged by the connection, and no folder appears.
    void app.ask({ type: 'putFolder', projectId, id: newId(), name }).catch(() => {})
  }
</script>

<NameDialog title={t.folders.create} {onclose} onsave={make} />
