<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { t } from '../lib/page-texts'
  import type { NoticeAbout } from '../lib/protocol'
  import { why } from '../lib/refusal'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Segmented from '../ui/Segmented.svelte'
  import TitledModal from '../ui/TitledModal.svelte'

  /** What this person is told of one bot, on every device. */
  type Props = { agentId: string; about: NoticeAbout; onchosen: (about: NoticeAbout) => void; onclose: () => void }
  let { agentId, about, onchosen, onclose }: Props = $props()

  const app = useApp()
  // svelte-ignore state_referenced_locally
  let chosen = $state<NoticeAbout>(about)
  let failure = $state<string>()

  async function save() {
    try {
      await app.ask({ type: 'setNoticeChoice', agentId, about: chosen })
      onchosen(chosen)
      onclose()
    } catch (error) {
      failure = why(error)
    }
  }
</script>

<TitledModal title={t.inside.about} {onclose}>
  <Segmented label={t.inside.about} fill wraps options={(['all', 'waiting', 'nothing'] as const).map((value) => ({ value, label: t.inside.aboutNames[value] }))} bind:value={chosen} />
  <p class="text-13 text-muted">{t.inside.aboutNote}</p>
  {#if failure}<Alert>{failure}</Alert>{/if}
  <div class="flex justify-end gap-2">
    <Button look="quiet" onclick={onclose}>{t.cancel}</Button>
    <Button look="strong" onclick={() => void save()}>{t.inside.save}</Button>
  </div>
</TitledModal>
