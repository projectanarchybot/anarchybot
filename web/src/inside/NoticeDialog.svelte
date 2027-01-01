<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { t } from '../lib/page-texts'
  import type { Agent, NoticeAbout } from '../lib/protocol'
  import Button from '../ui/Button.svelte'
  import Segmented from '../ui/Segmented.svelte'
  import Select from '../ui/Select.svelte'
  import SaveDialog from './SaveDialog.svelte'

  /** What this person is told of one bot, on every device. */
  type Props = {
    /** Without one, the bot is picked here among `among`. */
    agentId?: string
    among?: Agent[]
    about: NoticeAbout
    /** Kept as a choice of its own, which holds whatever the channels say. */
    exception?: boolean
    /** It is an exception already, which may be taken away. */
    removable?: boolean
    onchosen: (about: NoticeAbout) => void
    onclose: () => void
  }
  let { agentId, among = [], about, exception = false, removable = false, onchosen, onclose }: Props = $props()

  const app = useApp()
  // svelte-ignore state_referenced_locally
  let chosen = $state<NoticeAbout>(about)
  // svelte-ignore state_referenced_locally
  let bot = $state(agentId ?? among[0]!.id)
  let removing = false

  async function save() {
    // Left as it was on the page of the bot, nothing is said, which would undo an exception of `all`.
    if (!exception && chosen === about) return
    const away = removing
    // A refusal leaves the window open, where saving again is not taking away.
    removing = false
    const told = away ? 'all' : chosen
    await app.ask({ type: 'setNoticeChoice', agentId: bot, about: told, exception: exception && !away })
    onchosen(told)
  }
</script>

<SaveDialog title={t.inside.about} onsave={save} {onclose}>
  {#if agentId === undefined}
    <Select aria-label={t.notices.exceptions.bot} value={bot} onchoose={(one) => (bot = one)}>
      {#each among as one (one.id)}<option value={one.id}>{one.name}</option>{/each}
    </Select>
  {/if}
  <Segmented label={t.inside.about} fill wraps options={(['all', 'waiting', 'nothing'] as const).map((value) => ({ value, label: t.inside.aboutNames[value] }))} bind:value={chosen} />
  <p class="text-13 text-muted">{t.inside.aboutNote}</p>
  {#if removable}
    <!-- Not a button that sends the form by itself: Enter, which saves, would press it first. -->
    <Button
      class="h-11 self-start px-4.5 text-red-ink"
      onclick={(event) => {
        removing = true
        event.currentTarget.form?.requestSubmit()
      }}>{t.notices.exceptions.remove}</Button
    >
  {/if}
</SaveDialog>
