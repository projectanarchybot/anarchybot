<script lang="ts">
  import { narrow, useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import type { BotDownload } from '../lib/protocol'
  import { agentHref, newId } from '../lib/route'
  import { t } from '../lib/page-texts'
  import Alert from '../ui/Alert.svelte'
  import Ask from '../ui/Ask.svelte'
  import Button from '../ui/Button.svelte'
  import CheckRow from '../ui/CheckRow.svelte'
  import LockNote from '../ui/LockNote.svelte'

  type Props = { agentId: string; name: string; onclose: () => void }
  let { agentId, name, onclose }: Props = $props()

  const app = useApp()
  const asking = new Asking()

  /** What the bot has, to say how much would go. */
  let has = $state.raw<BotDownload>()
  let skills = $state(true)
  let tasks = $state(true)
  const along = $derived({ skills: skills && (has?.skills ?? 0) > 0, tasks: tasks && (has?.tasks ?? 0) > 0 })

  void asking.run(async () => {
    has = await app.ask({ type: 'botFile', agentId, skills: true, tasks: true })
  })

  const duplicate = () =>
    void asking.run(async () => {
      const id = newId()
      await app.ask({ type: 'duplicateBot', agentId, newId: id, ...along })
      onclose()
      location.hash = agentHref(id)
    })

  const download = () =>
    void asking.run(async () => {
      const file = await app.ask({ type: 'botFile', agentId, ...along })
      const link = document.createElement('a')
      link.href = URL.createObjectURL(new Blob([file.text], { type: 'application/json' }))
      // Without what a system does not take in the name of a file.
      link.download = `${file.name.replace(/[^\p{L}\p{N} _-]/gu, '').trim() || 'bot'}.bot.json`
      link.click()
      URL.revokeObjectURL(link.href)
      onclose()
    })
</script>

<Ask title={t.sharing.alongTitle(name)} {onclose}>
  <div class="flex flex-col">
    <CheckRow name={t.sharing.face} checked disabled />
    <CheckRow name={t.sharing.knows} detail={has && t.sharing.learned(has.skills)} disabled={!has?.skills} bind:checked={skills} />
    <CheckRow name={t.sharing.tasks} detail={has && t.sharing.arriveOffCount(has.tasks)} disabled={!has?.tasks} bind:checked={tasks} />
  </div>
  <LockNote text={t.sharing.never} />
  {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
  {#snippet actions()}
    <!-- A phone has no room for the three: the sheet closes by a touch outside, as the other dialogs do. -->
    {#if !narrow.current}<Button look="quiet" onclick={onclose}>{t.cancel}</Button>{/if}
    <Button aria-busy={asking.busy} onclick={duplicate}>{t.sharing.duplicate}</Button>
    <Button look="strong" class="h-10 px-4.5" aria-busy={asking.busy} onclick={download}>{t.sharing.download}</Button>
  {/snippet}
</Ask>
