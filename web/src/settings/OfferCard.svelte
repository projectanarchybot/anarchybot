<script lang="ts">
  import { onMount } from 'svelte'
  import { narrow, useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { t } from '../lib/page-texts'
  import type { Offering, OfferTopic, Often } from '../lib/protocol'
  import Alert from '../ui/Alert.svelte'
  import Bot from '../ui/Bot.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import { more } from '../ui/moreIcons'
  import Segmented from '../ui/Segmented.svelte'
  import Switch from '../ui/Switch.svelte'
  import SwitchLine from '../ui/SwitchLine.svelte'
  import { TIMES } from './groups'
  import QuietRow from './QuietRow.svelte'
  import RowsCard from './RowsCard.svelte'
  import SettingsCard from './SettingsCard.svelte'

  /** Whether the main bot offers help by itself, how often and about what. */
  const app = useApp()
  const asking = new Asking()
  let offering = $state.raw<Offering>()

  const bot = $derived(app.agent(app.assistantId!))
  const reaches = (Object.keys(TIMES) as Often[]).map((value) => ({ value, label: t.offering[value] }))
  const TOPICS = [
    { topic: 'deadlines', icon: 'calendarClock', tone: 'orange' },
    { topic: 'replies', icon: more.messages, tone: 'green' },
    { topic: 'next', icon: 'listChecks', tone: 'blue' },
    { topic: 'ideas', icon: 'sparkle', tone: 'violet' },
  ] as const

  const ask = (set?: Offering) => void asking.run(async () => (offering = await app.ask({ type: 'offering', set })))
  onMount(() => ask())

  // In turn, each over what the one before it left, so that two switches one after the other both hold.
  const turnTopic = (topic: OfferTopic, on: boolean) =>
    void asking.inTurn([topic, on], async () => {
      const others = (offering!.topics ?? []).filter((one) => one !== topic)
      offering = await app.ask({ type: 'offering', set: { ...offering!, topics: on ? [...others, topic] : others } })
    })
</script>

{#if offering}
  <SettingsCard group="oferecer" title={t.offering.ofBot(bot.name)} note={t.offering.approval}>
    {#snippet lead()}<Bot agent={bot} size={44} />{/snippet}
    {#snippet action()}
      <Switch aria-label={t.offering.title} bind:checked={() => offering!.on, (on) => ask({ ...offering!, on })} />
    {/snippet}
    {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
    <Segmented label={t.offering.reach} fill options={reaches} bind:value={() => offering!.reach, (reach) => ask({ ...offering!, reach })} />
    <p class="text-13 text-muted">{t.offering.howMany(TIMES[offering.reach])}</p>
    {#if offering.halved}<p class="text-13 text-muted">{t.offering.halved}</p>{/if}
  </SettingsCard>
  <RowsCard name="temas" title={t.settingsPage.groups.temas}>
    {#each TOPICS as { topic, icon, tone } (topic)}
      <li class="grid items-center py-2">
        <SwitchLine largerHelp name={t.offering.topics[topic].name} help={t.offering.topics[topic].example} get={() => offering!.topics?.includes(topic) ?? false} set={(on) => turnTopic(topic, on)}>
          {#snippet lead()}<IconTile {icon} {tone} size={32} />{/snippet}
        </SwitchLine>
      </li>
    {/each}
  </RowsCard>
  <RowsCard label={t.settingsPage.groups.silencio} name="silencio"><QuietRow toggle={false} /></RowsCard>
  {#if !narrow.current}<p class="px-1 text-13 text-muted">{t.offering.spends}</p>{/if}
{/if}
