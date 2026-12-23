<script lang="ts">
  import { untrack } from 'svelte'
  import { narrow, useApp } from '../lib/app.svelte'
  import { appOf } from '../lib/apps'
  import { Asking } from '../lib/asking.svelte'
  import { t } from '../lib/page-texts'
  import type { Workspace } from '../lib/protocol'
  import { faceOf } from '../routines/examples'
  import Alert from '../ui/Alert.svelte'
  import AppIcon from '../ui/AppIcon.svelte'
  import Bot from '../ui/Bot.svelte'
  import BotOptions from '../ui/BotOptions.svelte'
  import Button from '../ui/Button.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import Select from '../ui/Select.svelte'
  import SwitchLine from '../ui/SwitchLine.svelte'
  import { offersFor } from './offers'

  /** `class` is its width beside a page; on a phone it is the whole screen. */
  type Props = { app: 'email' | 'agenda'; workspace: Workspace; ondone: () => void; class?: string }
  let { app, workspace, ondone, class: width }: Props = $props()

  const session = useApp()
  const making = new Asking()
  const id = $props.id()
  // Made once, so that pressing again after a failure changes the same ones.
  const offers = untrack(() => offersFor(app, workspace))
  const chosen = $state(offers.map((_, at) => at === 0))
  let agentId = $state('')
  /** Something switched on waits for the person to say who does it. */
  const unchosen = $derived(agentId === '' && chosen.includes(true))
  const title = $derived(app === 'email' ? t.linking.offers.mailTitle : t.linking.offers.calendarTitle)

  async function start() {
    const done = await making.run(async () => {
      for (const [at, offer] of offers.entries()) if (chosen[at]) await session.ask(offer.make(agentId))
    })
    if (done) ondone()
  }
</script>

<svelte:element
  this={narrow.current ? 'main' : 'aside'}
  class={['flex min-h-0 min-w-0 flex-col max-mid:h-full max-mid:flex-1 mid:flex-none mid:overflow-hidden mid:rounded-[24px] mid:surface', width]}
  aria-labelledby={id}
>
  {#if narrow.current}
    <header class="flex h-15 flex-none items-center gap-2 px-3">
      <IconButton icon="chevronLeft" label={t.back} size={44} iconSize={22} onclick={ondone} />
      <p class="min-w-0 flex-1 text-16 font-semibold">{t.apps[app]}</p>
    </header>
  {/if}
  <div class="flex min-h-0 flex-1 flex-col gap-4.5 overflow-y-auto px-4 pt-5">
    <AppIcon app={appOf(app)} size={64} />
    <div class="flex flex-col gap-1">
      <svelte:element this={narrow.current ? 'h1' : 'h2'} class="text-[calc(24px*var(--letters,1))] leading-[30px] font-semibold" {id}>{title}</svelte:element>
      <p class="text-15 text-muted">{t.linking.offers.question}</p>
    </div>
    <ul class="flex flex-col gap-2.5">
      {#each offers as offer, at (offer.name)}
        <!-- The padding gives the words the same place with either border. -->
        <li class={['flex min-h-18 flex-none flex-col justify-center rounded-[22px] bg-panel text-15', chosen[at] ? 'border-2 border-blue px-3' : 'border border-line px-3.25']}>
          <SwitchLine name={offer.name} help={offer.when} roomy get={() => chosen[at]!} set={(on) => (chosen[at] = on)}>
            {#snippet lead()}<Bot agent={faceOf(offer.color)} size={40} state="listening" still />{/snippet}
          </SwitchLine>
        </li>
      {/each}
    </ul>
    <label class="flex flex-col gap-2 font-medium">
      {t.routinesPage.who}
      <Select class="w-full font-normal" value={agentId} onchoose={(id) => (agentId = id)}>
        <BotOptions agents={workspace.agents} chosen={agentId} />
      </Select>
    </label>
    {#if making.failure}<Alert>{making.failure}</Alert>{/if}
  </div>
  <footer class="flex flex-none flex-col gap-2 px-4 pt-2 pb-7">
    <Button look="strong" class="h-13 w-full text-15" aria-busy={making.busy} disabled={unchosen} onclick={() => void start()}>{t.linking.offers.start}</Button>
    <Button look="quiet" class="h-12 w-full" onclick={ondone}>{t.linking.offers.later}</Button>
  </footer>
</svelte:element>
