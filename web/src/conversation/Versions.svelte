<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import type { ConversationView, MessageView } from '../lib/conversation.svelte'
  import { t } from '../lib/page-texts'
  import Alert from '../ui/Alert.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import { more } from '../ui/moreIcons'
  import { wrote } from './EraseDialog.svelte'

  /** The arrows of a mended message, between what was said and answered before and now. */
  let { conversation, message, newest }: { conversation: ConversationView; message: MessageView; newest: boolean } = $props()

  const app = useApp()
  const asking = new Asking()
  const versions = $derived(message.versions!)

  function show(version: number) {
    void asking.run(() => app.ask({ type: 'showVersion', conversationId: conversation.id, messageId: message.id, version }))
  }
</script>

<!-- Which version this is, with no arrows for who did not write it or only reads, nor once something was said after it. -->
<div class="flex items-center justify-end gap-1 text-13 text-muted tabular-nums" role="group" aria-label={t.said.versions}>
  {#if newest && app.participates && wrote(app, message)}
    <IconButton icon="chevronLeft" label={t.said.older} size={44} look="muted" disabled={versions.at <= 1} onclick={() => show(versions.at - 1)} />
    <span role="status">{t.said.version(versions.at, versions.of)}</span>
    <IconButton icon={more.chevronRight} label={t.said.newer} size={44} look="muted" disabled={versions.at >= versions.of} onclick={() => show(versions.at + 1)} />
  {:else}
    <span>{t.said.version(versions.at, versions.of)}</span>
  {/if}
</div>
{#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
