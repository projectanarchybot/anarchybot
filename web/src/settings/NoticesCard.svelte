<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import type { NoticeKinds, Notices, NoticeWay } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import Alert from '../ui/Alert.svelte'
  import Segmented from '../ui/Segmented.svelte'
  import Switch from '../ui/Switch.svelte'
  import ItemRow from './ItemRow.svelte'
  import SettingsCard from './SettingsCard.svelte'

  type Props = { notices: Notices; wanted: boolean }
  let { notices, wanted }: Props = $props()

  const app = useApp()
  const asking = new Asking()

  /** Which way the switches are about, when there is more than one. */
  let chosen = $state<NoticeWay>('push')
  const way = $derived(notices.bot ? chosen : 'push')
  const kinds = $derived(notices[way])

  const turn = (kind: keyof NoticeKinds, on: boolean) =>
    void asking.run(() => app.change({ type: 'setNotices', way, kinds: { ...kinds, [kind]: on } }))
  const turnText = (on: boolean) => void asking.run(() => app.change({ type: 'setNoticeText', on }))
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
  {#if notices.bot}
    <Segmented
      label={t.notices.way}
      fill
      options={[
        { value: 'push', label: t.notices.browser },
        { value: 'telegram', label: 'Telegram' },
      ]}
      bind:value={chosen}
    />
  {/if}
  <ul class="flex flex-col gap-2">
    {#each ['requests', 'answers', 'routines', 'reminders', 'limit'] as const as kind (kind)}
      {@render row(t.notices[kind], t.notices[`${kind}Note`], kinds[kind], (on) => turn(kind, on))}
    {/each}
    {@render row(t.notices.withText, t.notices.withTextNote, notices.withText, turnText)}
  </ul>
</SettingsCard>
