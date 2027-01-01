<script lang="ts">
  import { onMount } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { t } from '../lib/page-texts'
  import type { ServerInvite } from '../lib/protocol'
  import Alert from '../ui/Alert.svelte'
  import CopyField from '../ui/CopyField.svelte'
  import Dialog from '../ui/Dialog.svelte'

  /** The one line that puts the program on a server without a screen, already in the account. */
  let { onclose }: { onclose: () => void } = $props()

  const app = useApp()
  const asking = new Asking()
  let invite = $state.raw<ServerInvite>()

  onMount(() => void asking.run(async () => (invite = await app.ask({ type: 'serverInvite' }))))
</script>

<Dialog title={t.servers.add} cancelLabel={t.close} {onclose} onsubmit={() => {}}>
  <div class="flex flex-col gap-4 text-13">
    <p>{t.servers.addHow}</p>
    {#if invite}
      <CopyField value={invite.line} text={invite.line} label={t.servers.addLine} aria-label={t.servers.addLine} />
      <p class="text-muted">{t.servers.addOnce(invite.minutes)}</p>
    {/if}
    {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
  </div>
</Dialog>
