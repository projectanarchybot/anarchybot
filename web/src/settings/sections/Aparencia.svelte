<script lang="ts">
  import { useApp } from '../../lib/app.svelte'
  import { t } from '../../lib/page-texts'
  import Bot from '../../ui/Bot.svelte'
  import BackgroundCard from '../BackgroundCard.svelte'
  import LanguageCard from '../LanguageCard.svelte'
  import LinkCardsCard from '../LinkCardsCard.svelte'
  import ModeCard from '../ModeCard.svelte'
  import ThemeCard from '../ThemeCard.svelte'
  import VoiceCard from '../VoiceCard.svelte'
  import WayCard from '../WayCard.svelte'
  import type { Part } from './part'

  let { workspace, settings }: Part = $props()

  const app = useApp()
  /** The bot that answers in the sample: the person's assistant, or else the first there is. */
  const bot = $derived(workspace.agents.find((one) => one.id === app.assistantId) ?? workspace.agents[0])
  const words = $derived(t.settingsSections)
</script>

<!-- How a conversation looks, which follows what is chosen below at once. -->
<div class="flex flex-none flex-col gap-2 rounded-3xl border border-line bg-window p-4" role="img" aria-label={words.sample}>
  <p class="self-end rounded-[18px] bg-strong px-3.5 py-2.5 text-on-strong">{words.sampleAsk}</p>
  <div class="flex items-end gap-2">
    {#if bot}<Bot agent={bot} size={32} />{/if}
    <p class="rounded-[18px] border border-line bg-panel px-3.5 py-2.5">{words.sampleAnswer}</p>
  </div>
</div>
<ThemeCard />
<BackgroundCard />
<LanguageCard />
<VoiceCard />
{#if app.owns}<LinkCardsCard on={settings.linkCards} />{/if}
<WayCard />
<ModeCard />
