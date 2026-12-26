<script lang="ts">
  import { computerSaid } from '../lib/computer'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import type { ConversationView } from '../lib/conversation.svelte'
  import { t } from '../lib/page-texts'
  import TextField from '../sites/TextField.svelte'
  import Alert from '../ui/Alert.svelte'
  import Command from '../ui/Command.svelte'
  import Dialog from '../ui/Dialog.svelte'

  type Props = { conversation: ConversationView; onclose: () => void }
  let { conversation, onclose }: Props = $props()

  const app = useApp()
  const computer = $derived(computerSaid(app.workspace))
  const asking = new Asking()
  let label = $state('')
  let link = $state<string>()

  function create() {
    if (link) return onclose()
    void asking.run(async () => {
      link = await app.ask({ type: 'invite', label: label.trim(), role: 'guest', conversationId: conversation.id })
    })
  }
</script>

<!-- A link for one person from outside, to this group alone. -->
<Dialog title={t.teams.guestTitle} submitLabel={link ? t.teams.done : t.teams.guestCreate} busy={asking.busy} {onclose} onsubmit={create} width={440}>
  <div class="flex flex-col gap-3.5">
    {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
    <TextField label={t.teams.guestName} bind:value={label} required maxlength={80} />
    <p class="text-13 text-muted">{t.teams.guestNote(computer.in)}</p>
    <div role="status" class="empty:hidden">
      {#if link}<Command command={link} label={t.people.copyLink} />{/if}
    </div>
  </div>
</Dialog>
