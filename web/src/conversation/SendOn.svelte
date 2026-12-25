<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import type { ConversationView } from '../lib/conversation.svelte'
  import { list } from '../lib/format'
  import { t } from '../lib/page-texts'
  import { newId } from '../lib/route'
  import Alert from '../ui/Alert.svelte'
  import BotStack from '../ui/BotStack.svelte'
  import CheckRow from '../ui/CheckRow.svelte'
  import Dialog from '../ui/Dialog.svelte'
  import SearchField from '../ui/SearchField.svelte'

  /** Sends an answer on to groups, which are the conversations with more than one bot. */
  type Props = { conversation: ConversationView; messageId: string; onclose: () => void; onsent: () => void }
  let { conversation, messageId, onclose, onsent }: Props = $props()

  const app = useApp()
  const asking = new Asking()
  let sought = $state('')
  let chosen = $state<Record<string, boolean>>({})

  const groups = $derived((app.workspace?.conversations ?? []).filter((one) => one.agentIds.length > 1 && one.id !== conversation.id))
  const found = $derived(groups.filter((one) => one.title.toLocaleLowerCase(t.language).includes(sought.trim().toLocaleLowerCase(t.language))))
  const targets = $derived(groups.filter((one) => chosen[one.id]))

  const send = () =>
    void asking.run(async () => {
      await app.ask({
        type: 'sendOn',
        conversationId: conversation.id,
        messageId,
        targets: targets.map((one) => ({ conversationId: one.id, messageId: newId() })),
      })
      onsent()
      onclose()
    })
</script>

<Dialog title={t.sendOn.title} submitLabel={groups.length > 0 ? t.sendOn.send : undefined} busy={asking.busy} dimmed {onclose} onsubmit={() => targets.length > 0 && send()} width={440}>
  {#if groups.length === 0}
    <p class="text-muted">{t.sendOn.none}</p>
  {:else}
    <div class="flex flex-col gap-3">
      <SearchField label={t.sendOn.search} bind:value={sought} />
      <div class="flex flex-col gap-1">
        {#each found as group (group.id)}
          {const agents = $derived(app.agentsOf(group.agentIds))}
          <CheckRow name={group.title} detail={list(agents.map((agent) => agent.name))} boxLast bind:checked={() => chosen[group.id] ?? false, (value) => (chosen[group.id] = value)}>
            {#snippet start()}<BotStack {agents} size={40} />{/snippet}
          </CheckRow>
        {/each}
      </div>
    </div>
  {/if}
  {#if asking.failure}<Alert class="mt-3">{asking.failure}</Alert>{/if}
</Dialog>
