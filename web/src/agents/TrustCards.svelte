<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { t } from '../lib/page-texts'
  import type { AgentColor, Area, Autonomy, Connector, Level, Reach, Trust } from '../lib/protocol'
  import SpendingTools from './SpendingTools.svelte'
  import { why } from '../lib/refusal'
  import Alert from '../ui/Alert.svelte'
  import Icon from '../ui/Icon.svelte'
  import type { IconSource } from '../ui/icons'
  import IconTile from '../ui/IconTile.svelte'
  import { more } from '../ui/moreIcons'
  import Segmented from '../ui/Segmented.svelte'

  /**
   * What a bot does without asking, and how far it goes. Each choice is kept at once: it is not
   * of the profile, which the bot's own tools may change.
   */
  type Props = {
    agentId: string
    autonomy: Autonomy
    /** The connected apps the bot uses. */
    connectors: Connector[]
    /** Whether it opens pages at all. */
    browses: boolean
  }
  let { agentId, autonomy, connectors, browses }: Props = $props()

  const app = useApp()

  const AREAS: { area: Area; icon: IconSource; tone: AgentColor | 'red' }[] = [
    { area: 'calendar', icon: 'calendar', tone: 'red' },
    { area: 'mail', icon: 'mail', tone: 'blue' },
    { area: 'messages', icon: 'messageCircle', tone: 'green' },
    { area: 'purchases', icon: 'shoppingBasket', tone: 'orange' },
    { area: 'files', icon: more.fileText, tone: 'violet' },
  ]
  const LEVELS = (['looks', 'prepares', 'does'] as const).map((value) => ({ value, label: t.trust.levels[value] }))
  const REACHES = (['reads', 'changes', 'all'] as const).map((value) => ({ value, label: t.trust.reach[value] }))

  let trust = $state.raw<Trust>()
  let failure = $state<string>()
  /** One choice is sent after the other, so that the last one made is the one that stays. */
  let sending = Promise.resolve()

  /** Only a bot that asks sometimes or goes ahead is let do anything alone. */
  const alone = $derived(autonomy === 'ask' || autonomy === 'act')

  /** How it goes where nothing was chosen, as its level has it. */
  function usual(area: Area): Level {
    if (autonomy === 'read') return 'looks'
    if (autonomy === 'careful') return 'prepares'
    if (area === 'files') return 'does'
    return area === 'messages' && autonomy === 'act' ? 'does' : 'prepares'
  }

  async function load() {
    trust = await app.ask({ type: 'trust', agentId })
  }
  load().catch((error: unknown) => (failure = why(error)))

  function save(next: Trust) {
    trust = next
    failure = undefined
    sending = sending
      .then(() => app.ask({ type: 'setTrust', agentId, trust: next }))
      // Read again: the server writes each site its own way.
      .then(load)
      .catch(async (error: unknown) => {
        failure = why(error)
        await load().catch(() => {})
      })
  }

  function chooseSites(typed: string) {
    const sites = typed.split(/[\s,]+/).filter(Boolean)
    save({ ...trust!, sites: sites.length > 0 ? sites : undefined })
  }
</script>

{#if trust}
  <section class="card flex-none gap-3! rounded-3xl! p-5!" aria-labelledby="trust-title">
    <div class="flex items-center gap-3">
      <IconTile icon="shield" tone="blue" />
      <h3 class="flex-1 text-16 font-semibold" id="trust-title">{t.trust.title}</h3>
    </div>
    <p class="text-13 text-muted">{t.trust.note}</p>
    {#if failure}<Alert>{failure}</Alert>{/if}
    <ul class="flex flex-col gap-3">
      {#each AREAS as { area, icon, tone } (area)}
        <li class="flex flex-col gap-2.5 py-1">
          <div class="flex items-center gap-3">
            <IconTile {icon} {tone} />
            <div class="min-w-0 flex-1">
              <p class="leading-5 font-semibold">{t.trust.areas[area]}</p>
              <p class="truncate text-13 text-muted">{t.trust.areaHelp[area]}</p>
            </div>
          </div>
          <Segmented
            label={t.trust.areas[area]}
            fill
            options={LEVELS}
            bind:value={() => trust!.areas[area] ?? usual(area), (level) => save({ ...trust!, areas: { ...trust!.areas, [area]: level } })}
          />
        </li>
      {/each}
    </ul>
    <div class="h-px bg-line" aria-hidden="true"></div>
    <div class="flex items-center gap-2.5 text-13 text-muted">
      <Icon name="hand" size={18} />
      <p class="flex-1">{t.trust.pay}</p>
    </div>
    {#if !alone}<p class="text-13 text-muted">{t.trust.stillAsks}</p>{/if}
  </section>

  {#if browses || connectors.length > 0}
    <section class="card flex-none gap-3! rounded-3xl! p-5!" aria-labelledby="reach-title">
      <h3 class="text-16 font-semibold" id="reach-title">{t.trust.reachTitle}</h3>
      {#if browses}
        <label class="flex flex-col gap-2 font-medium">
          {t.trust.sites}
          <textarea
            class="control min-h-18 resize-y py-3 font-normal max-mid:text-16"
            autocomplete="off"
            spellcheck="false"
            aria-describedby="sites-help"
            value={trust.sites?.join('\n') ?? ''}
            onchange={(event) => chooseSites(event.currentTarget.value)}
          ></textarea>
        </label>
        <p class="text-13 text-muted" id="sites-help">{t.trust.sitesHelp}</p>
      {/if}
      {#each connectors as { id, name } (id)}
        <div class="flex flex-col gap-2">
          <p class="font-medium">{name}</p>
          <Segmented
            label={name}
            fill
            options={REACHES}
            bind:value={() => trust!.apps[id] ?? 'all', (reach: Reach) => save({ ...trust!, apps: { ...trust!.apps, [id]: reach } })}
          />
          <SpendingTools
            {agentId}
            connectorId={id}
            marked={trust.spends?.[id] ?? {}}
            mark={(tool, spends) => save({ ...trust!, spends: { ...trust!.spends, [id]: { ...trust!.spends?.[id], [tool]: spends } } })}
          />
        </div>
      {/each}
      {#if connectors.length > 0}<p class="text-13 text-muted">{t.trust.reachHelp}</p>{/if}
    </section>
  {/if}
{:else if failure}
  <Alert>{failure}</Alert>
{/if}
