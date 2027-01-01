<script lang="ts">
  import ChoiceRow from '../care/ChoiceRow.svelte'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import type { NoticeKinds, Notices, NoticeWay } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import Alert from '../ui/Alert.svelte'
  import BrandMark from '../ui/BrandMark.svelte'
  import { markOf } from '../ui/brands'
  import Segmented from '../ui/Segmented.svelte'
  import SwitchLine from '../ui/SwitchLine.svelte'
  import { chatNames } from './chats'
  import { choicesFor, LEVELS, levelOf, type Level } from './noticeLevel'
  import SettingsCard from './SettingsCard.svelte'

  type Props = { notices: Notices; wanted: boolean }
  let { notices, wanted }: Props = $props()

  const app = useApp()
  const asking = new Asking()
  const name = $props.id()

  /** A third way does not fit the card: only the first chat connected has choices of its own here. */
  const chat = $derived<Exclude<NoticeWay, 'push'> | undefined>(notices.bot ? 'telegram' : notices.number ? 'whatsapp' : notices.slackBot ? 'slack' : notices.discordBot ? 'discord' : undefined)
  /** The ways there are, and which one the switches are about. */
  const ways = $derived<{ value: NoticeWay; label: string }[]>([{ value: 'push', label: t.notices.browser }, ...(chat ? [{ value: chat, label: chatNames[chat] }] : [])])
  let chosen = $state<NoticeWay>('push')
  const way = $derived(ways.some((one) => one.value === chosen) ? chosen : 'push')
  const kinds = $derived(notices[way])

  /** Opened by hand, the switches stay even when what they say is one of the levels. */
  let byHand = $state(false)
  const level = $derived(byHand ? 'custom' : levelOf(notices))

  function choose(value: Level | 'custom') {
    byHand = value === 'custom'
    if (value === 'custom') return
    void asking.inTurn(value, async () => {
      for (const choice of choicesFor(value)) await app.change({ type: 'setNotices', ...choice })
    })
  }

  function turn(kind: keyof NoticeKinds, on: boolean) {
    const of = way
    byHand = true
    void asking.inTurn([of, kind, on], () => app.change({ type: 'setNotices', way: of, kinds: { ...notices[of], [kind]: on } }))
  }
</script>

<SettingsCard group="avisos" {wanted}>
  {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
  <div class="flex flex-col gap-2" role="radiogroup" aria-label={t.settingsPage.groups.avisos}>
    {#each [...LEVELS, 'custom'] as const as value (value)}
      <ChoiceRow {name} {value} bind:picked={() => level, choose} title={t.notices.levels[value].name} detail={t.notices.levels[value].detail} wrap />
    {/each}
  </div>
  {#if level === 'custom'}
    {#if ways.length > 1}
      <Segmented label={t.notices.way} fill options={ways} bind:value={chosen}>
        {#snippet lead(one)}<BrandMark src={markOf(one)} size={18} />{/snippet}
      </Segmented>
    {/if}
    <div class="flex flex-col gap-2">
      {#each ['requests', 'answers', 'routines', 'reminders', 'limit'] as const as kind (kind)}
        <SwitchLine name={t.notices[kind]} help={t.notices[`${kind}Note`]} get={() => kinds[kind]} set={(on) => turn(kind, on)} />
      {/each}
    </div>
  {/if}
</SettingsCard>
