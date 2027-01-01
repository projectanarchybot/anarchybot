<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import type { NoticeWay, SettingsQuestion } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import RemoveButton from '../ui/RemoveButton.svelte'

  type Props = {
    way: Exclude<NoticeWay, 'push'>
    chatting: string
    change: (question: SettingsQuestion) => Promise<boolean>
  }
  let { way, chatting, change }: Props = $props()

  const app = useApp()
</script>

<p>{chatting}</p>
<!-- The owner disconnects everything instead. -->
{#if !app.owns}
  <RemoveButton label={t.notices.untie} title={t.notices.untieTitle} text={t.notices.untieText} onremove={() => void change({ type: 'untieChat', way })} />
{/if}
