<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import type { NoticeWay, SettingsQuestion } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import RemoveButton from '../ui/RemoveButton.svelte'
  import { takeFocus } from './chats'

  type Props = {
    way: Exclude<NoticeWay, 'push'>
    chatting: string
    change: (question: SettingsQuestion) => Promise<boolean>
    /** It was tied while this window was open, and what held the focus is gone. */
    arrived?: boolean
  }
  let { way, chatting, change, arrived = false }: Props = $props()

  const app = useApp()
</script>

<p class="rounded-[14px]" tabindex={arrived ? -1 : undefined} {@attach arrived ? takeFocus : undefined}>{chatting}</p>
<!-- The owner disconnects everything instead. -->
{#if !app.owns}
  <RemoveButton label={t.notices.untie} title={t.notices.untieTitle} text={t.notices.untieText} onremove={() => void change({ type: 'untieChat', way })} />
{/if}
