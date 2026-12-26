<script lang="ts">
  import { onMount } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { t } from '../lib/page-texts'
  import type { ReportReason } from '../lib/protocol'
  import Alert from '../ui/Alert.svelte'
  import Dialog from '../ui/Dialog.svelte'
  import Field from '../ui/Field.svelte'
  import Select from '../ui/Select.svelte'
  import SwitchLine from '../ui/SwitchLine.svelte'

  /** Reports an answer of a bot to who takes care of this server and, when there is where, to who makes anarchy. */
  type Props = { conversationId: string; messageId: string; onclose: () => void }
  let { conversationId, messageId, onclose }: Props = $props()

  const app = useApp()
  const asking = new Asking()

  let reason = $state<ReportReason>('offensive')
  let note = $state('')
  let sent = $state(false)
  let onward = $state(false)
  let answer = $state(false)

  // Not knowing, the window says what it says of a server that sends nothing on.
  onMount(() => void app.ask({ type: 'reportsOnward' }).then((on) => (onward = on), () => {}))

  const send = () =>
    void asking.run(async () => {
      await app.ask({ type: 'reportAnswer', conversationId, messageId, reason, note: note.trim(), answer: onward && answer })
      sent = true
    })
</script>

<Dialog title={t.report.menu} submitLabel={sent ? undefined : t.report.send} cancelLabel={sent ? t.close : undefined} busy={asking.busy} {onclose} onsubmit={send} width={440}>
  <div class="flex flex-col gap-3.5">
    {#if sent}
      <p role="status">{t.report.sent}</p>
    {:else}
      <p class="text-13 text-muted">{onward ? t.report.whoOnward : t.report.who}</p>
      <Field label={t.report.why}>
        {#snippet children(field)}
          <Select class="w-full" value={reason} onchoose={(chosen) => (reason = chosen as ReportReason)} {...field}>
            {#each Object.entries(t.report.reasons) as [key, name] (key)}
              <option value={key}>{name}</option>
            {/each}
          </Select>
        {/snippet}
      </Field>
      <textarea class="control min-h-24 resize-y py-3.5 max-mid:text-16" aria-label={t.report.more} placeholder={t.report.more} maxlength="500" bind:value={note}></textarea>
      {#if onward}<SwitchLine name={t.report.alsoAnswer} get={() => answer} set={(on) => (answer = on)} />{/if}
      {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
    {/if}
  </div>
</Dialog>
