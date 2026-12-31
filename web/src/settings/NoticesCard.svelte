<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import type { NoticeKinds, Notices, NoticeWay } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import Alert from '../ui/Alert.svelte'
  import BrandMark from '../ui/BrandMark.svelte'
  import { markOf } from '../ui/brands'
  import Segmented from '../ui/Segmented.svelte'
  import Switch from '../ui/Switch.svelte'
  import { chatNames } from './chats'
  import ItemRow from './ItemRow.svelte'
  import QuietRow from './QuietRow.svelte'
  import SettingsCard from './SettingsCard.svelte'

  type Props = { notices: Notices; wanted: boolean }
  let { notices, wanted }: Props = $props()

  const app = useApp()
  const asking = new Asking()

  /** A third way does not fit the card: only the first chat connected has choices of its own here. */
  const chat = $derived<Exclude<NoticeWay, 'push'> | undefined>(notices.bot ? 'telegram' : notices.number ? 'whatsapp' : notices.slackBot ? 'slack' : notices.discordBot ? 'discord' : undefined)
  /** The ways there are, and which one the switches are about. */
  const ways = $derived<{ value: NoticeWay; label: string }[]>([{ value: 'push', label: t.notices.browser }, ...(chat ? [{ value: chat, label: chatNames[chat] }] : [])])
  let chosen = $state<NoticeWay>('push')
  const way = $derived(ways.some((one) => one.value === chosen) ? chosen : 'push')
  const kinds = $derived(notices[way])

  function turn(kind: keyof NoticeKinds, on: boolean) {
    const of = way
    void asking.inTurn([of, kind, on], () => app.change({ type: 'setNotices', way: of, kinds: { ...notices[of], [kind]: on } }))
  }
  const turnText = (on: boolean) => void asking.inTurn(on, () => app.change({ type: 'setNoticeText', on }))
  const turnRemind = (on: boolean) => void asking.inTurn(on, () => app.change({ type: 'setRemindUnread', on }))
</script>

{#snippet row(title: string, detail: string, on: boolean, set: (on: boolean) => void)}
  <ItemRow {title} {detail}>
    {#snippet end()}
      <Switch aria-label={title} bind:checked={() => on, set} />
    {/snippet}
  </ItemRow>
{/snippet}

<SettingsCard group="avisos" {wanted}>
  {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
  {#if ways.length > 1}
    <Segmented label={t.notices.way} fill options={ways} bind:value={chosen}>
      {#snippet lead(one)}<BrandMark src={markOf(one)} size={18} />{/snippet}
    </Segmented>
  {/if}
  <ul class="flex flex-col gap-2">
    {#each ['requests', 'answers', 'routines', 'reminders', 'limit'] as const as kind (kind)}
      {@render row(t.notices[kind], t.notices[`${kind}Note`], kinds[kind], (on) => turn(kind, on))}
    {/each}
    {@render row(t.notices.withText, t.notices.withTextNote, notices.withText, turnText)}
    {#if notices.bot?.tied}
      {@render row(t.notices.remind, t.notices.remindNote, notices.remindUnread, turnRemind)}
    {/if}
    <QuietRow />
  </ul>
</SettingsCard>
