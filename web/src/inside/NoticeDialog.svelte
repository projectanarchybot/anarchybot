<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { t } from '../lib/page-texts'
  import type { NoticeAbout } from '../lib/protocol'
  import Segmented from '../ui/Segmented.svelte'
  import SaveDialog from './SaveDialog.svelte'

  /** What this person is told of one bot, on every device. */
  type Props = { agentId: string; about: NoticeAbout; onchosen: (about: NoticeAbout) => void; onclose: () => void }
  let { agentId, about, onchosen, onclose }: Props = $props()

  const app = useApp()
  // svelte-ignore state_referenced_locally
  let chosen = $state<NoticeAbout>(about)

  async function save() {
    await app.ask({ type: 'setNoticeChoice', agentId, about: chosen })
    onchosen(chosen)
  }
</script>

<SaveDialog title={t.inside.about} onsave={save} {onclose}>
  <Segmented label={t.inside.about} fill wraps options={(['all', 'waiting', 'nothing'] as const).map((value) => ({ value, label: t.inside.aboutNames[value] }))} bind:value={chosen} />
  <p class="text-13 text-muted">{t.inside.aboutNote}</p>
</SaveDialog>
