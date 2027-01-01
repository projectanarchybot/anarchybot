<script lang="ts">
  import { computerSaid, programElsewhere } from '../lib/computer'
  import { onDestroy, untrack } from 'svelte'
  import { choosable } from '../lib/agents'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { list } from '../lib/format'
  import { t } from '../lib/page-texts'
  import type { Connector, Flow, Routine, Workspace } from '../lib/protocol'
  import AtTheComputer from '../settings/AtTheComputer.svelte'
  import { askHelper } from '../things/ask'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Dialog from '../ui/Dialog.svelte'
  import Icon from '../ui/Icon.svelte'
  import Segmented from '../ui/Segmented.svelte'
  import { changed, type Chosen } from './levels'
  import { LinkFlow } from './linking.svelte'
  import { Registering } from './registering.svelte'
import { guided } from './registration'
  import RegistrationFields from './RegistrationFields.svelte'
  import ServiceCard from './ServiceCard.svelte'
  import ServiceHead from './ServiceHead.svelte'
  import { partsOf, servicesOf, standingIn, standingOf, wordsOf, type Service } from './services'
  import WaitingAtSite from './WaitingAtSite.svelte'
  import WhoUses from './WhoUses.svelte'
  import { s } from './words'

  type Props = {
    service: Service
    /** The account the person uses, when it is linked. */
    connector: Connector | undefined
    workspace: Workspace
    /** Adds it by hand, where it only takes programs it knows. Absent for who may not. */
    onown?: (service: Service) => void
    /** Links one that takes a key. Absent for who may not. */
    onkey?: (service: Service) => void
    /** Goes to a part of the service, or from a part back to the whole. */
    onopen: (service: Service) => void
    /** Opens the bot people talk to, where the service has one besides. */
    ontalk?: () => void
    onclose: () => void
  }
  let { service, connector, workspace, onown, onkey, onopen, ontalk, onclose }: Props = $props()

  const app = useApp()
  const computer = $derived(computerSaid(app.workspace))
  const flow = new LinkFlow(app)
  const asking = new Asking()
  onDestroy(() => flow.stop())

  let house = $state<'mine' | 'house'>('mine')
  let chosen = $state<Partial<Record<string, Chosen>>>({})
  let aboutShown = $state(false)

  // The dialog is of one service from the start to the end.
  const form = untrack(() => (service.registration ? new Registering(app, service.registration) : undefined))
  const whole = $derived(servicesOf(app.settings?.store).find((one) => one.key === service.part))
  const words = $derived(wordsOf(service))
  const standing = $derived(standingIn(service, app.settings))
  const vault = $derived(service.enters === 'vault')
  /** Entered by our one registration: nothing has to be registered here. */
  const ours = $derived(app.settings?.entry.providers.some((one) => one === service.registration) === true)
  const unopened = $derived(form !== undefined && !form.registered && !ours)
  const byUs = $derived(form !== undefined && !guided(form.provider))
  /** What is linked already still says who uses it. */
  const missing = $derived(unopened && !(byUs && connector && standing === 'linked'))
  /** Nothing the person can do until we have our registration; not said before the settings arrive. */
  const soon = $derived(missing && byUs && app.settings !== undefined)
  /** What we register is shown only to who already typed one of their own, to keep or erase it. */
  const registering = $derived(!byUs || form?.registered !== undefined)
  /** The accounts of E-mail or of Agenda that already are of Google, for the part that goes into them. */
  const used = $derived(service.enters === 'app' ? (app.settings?.google[service.key === 'google-gmail' ? 'mail' : 'calendar'] ?? []) : [])
  const signed = $derived(used.find((one) => one.signedIn))
  const byKey = $derived(service.enters === 'key')
  const bots = $derived(choosable(workspace.agents))
  /** What the list of the store says against it, linked or not. */
  const listing = $derived(connector?.listing ?? (app.settings?.store?.down?.includes(service.key) ? 'down' : undefined))
  /** An address of this computer is added by hand, and only at the computer of the server. */
  const local = $derived(service.enters === 'local')
  const elsewhere = $derived(app.settings?.programs && app.settings.programs !== 'here' ? app.settings.programs : undefined)
  /** The house's account is changed by who runs the house; one's own, by oneself. */
  const mayChange = $derived(app.participates && (!connector || connector.mine === true || app.manages))
  const waiting = $derived(flow.step.at === 'waiting' && standing !== 'linked' ? flow.step : undefined)

  // Back from the page of the service: nothing is left to wait for.
  $effect(() => {
    if (standing === 'linked' && untrack(() => flow.step.at) === 'waiting') flow.stop()
  })

  const status = $derived.by((): [string, string] => {
    if (listing) return [s.listing[listing], listing === 'unchecked' ? 'text-muted' : 'text-red-ink']
    if (!connector) {
      if (service.registration && !byUs && !app.settings?.registrations.some((one) => one.provider === service.registration)) return [form?.words?.missing ?? '', 'text-muted']
      if (signed) return [s.signedAs(signed.name), 'text-green-ink']
      if (used[0]) return [s.withPassword(used[0].name), 'text-muted']
      return standing === 'off' || soon ? [s.official(service.name), 'text-muted'] : [s.isLinked, 'text-green-ink']
    }
    if (standing === 'ended') return [s.enterAgain, 'text-red-ink']
    if (standing === 'unfinished') return [s.unfinished, 'text-muted']
    if (standing === 'wrong') return [t.connectors.errors[connector.error!], 'text-red-ink']
    return [connector.mine ? s.linkedMine : s.linkedHouse, 'text-green-ink']
  })

  /** What stopped for want of the entry: the routines and flows of its bots, and then the bots. */
  let routines = $state.raw<Routine[]>([])
  let flows = $state.raw<Flow[]>([])
  if (untrack(() => standingOf(connector)) === 'ended') {
    app.ask({ type: 'routines' }).then(
      (latest) => (routines = latest.list),
      () => {},
    )
    app.ask({ type: 'flows' }).then(
      (latest) => (flows = latest),
      () => {},
    )
  }
  const without = $derived.by(() => {
    const ids = new Set(connector?.bots?.map((one) => one.agentId))
    return [
      ...routines.filter((one) => one.on && ids.has(one.agentId)).map((one) => s.routine(one.name)),
      ...flows.filter((one) => one.steps.some((step) => step.agentId && ids.has(step.agentId))).map((one) => s.flow(one.name)),
      ...bots.filter((bot) => ids.has(bot.id)).map((bot) => s.bot(bot.name)),
    ]
  })

  function link(): void {
    if (byKey) return onkey?.(service)
    if (local) return onown?.(service)
    // Signing in again keeps whose the account is.
    void flow.start(service.key, connector ? !connector.mine : house === 'house', service.enters === 'browser' || service.enters === 'app')
  }

  function save(): void {
    const levels = changed(connector!.bots, chosen)
    if (levels.length === 0) return onclose()
    void asking.run(async () => {
      await app.change({ type: 'setServiceLevels', id: connector!.id, levels })
      onclose()
    })
  }

  const unlink = () =>
    void asking.run(async () => {
      flow.stop()
      await app.change({ type: 'unlinkService', id: connector!.id })
      onclose()
    })

  /** What the button at the foot does, when it does anything. */
  const primary = $derived.by((): { label: string; run: () => void } | undefined => {
    // Nothing is linked from here, where the service only goes back to the computer of the server.
    if (waiting || flow.step.at === 'atTheComputer') return
    // A vault and the whole of Google are only registered; their parts are linked one by one.
    if (missing || vault) return form?.action
    if (service.enters === 'parts') return
    if (service.enters === 'app') return signed || !app.participates ? undefined : { label: s.link, run: link }
    if (!mayChange) return
    // One that moved is entered again, unless who uses it was being changed.
    if (standing === 'linked') {
      const moved = listing === 'moved' && !unopened && changed(connector!.bots, chosen).length === 0
      return moved ? { label: s.enterAgainNow, run: link } : { label: t.form.save, run: save }
    }
    if (!connector && listing === 'down') return
    if (local && (connector || elsewhere || !onown)) return
    if (byKey && (connector || !onkey)) return
    const label = flow.step.at === 'slow' || standing === 'wrong' ? s.tryAgain : { off: s.link, unfinished: s.enter, ended: s.enterAgainNow }[standing]
    return { label, run: link }
  })

  const failure = $derived(flow.asking.failure ?? asking.failure ?? (flow.step.at === 'slow' ? s.slow : undefined))
  const busy = $derived(flow.asking.busy || asking.busy || (form?.asking.busy ?? false))
</script>

{#snippet note(icon: 'shield' | 'wallet', text: string, tone = 'text-muted')}
  <p class="flex items-start gap-2 text-13 text-muted">
    <Icon name={icon} size={17} class={tone} />
    <span class="min-w-0 flex-1">{text}</span>
  </p>
{/snippet}

{#snippet aside()}
  {#if connector}
    {#if mayChange}<Button look="quiet" class="h-10 px-2 max-mid:h-11" onclick={unlink}>{s.unlink}</Button>{/if}
  {:else}
    <Button look="quiet" class="h-10 px-2 max-mid:h-11" aria-expanded={aboutShown} onclick={() => (aboutShown = !aboutShown)}>{s.site}</Button>
  {/if}
{/snippet}

<!-- What a service is for and, once linked, who uses it. -->
{#snippet comingSoon()}
  {#if soon}<p class="text-muted">{s.soon}</p>{/if}
{/snippet}

{#snippet registration()}
  {#if form}<RegistrationFields {form} name={whole?.name ?? service.name} />{/if}
{/snippet}

<Dialog title={service.name} width={420} submitLabel={primary?.label} {busy} {aside} onback={whole ? () => onopen(whole) : undefined} {onclose} onsubmit={() => primary?.run()}>
  <div class="flex flex-col gap-4">
    <ServiceHead {service} {status} />
    {#if failure}<Alert>{failure}</Alert>{/if}

    {#if waiting}
      <WaitingAtSite step={waiting} name={service.name} onagain={link} />
    {:else if flow.step.at === 'atTheComputer'}
      <AtTheComputer name={service.name} />
    {:else if standing === 'ended'}
      <p>{s.ended(service.name)}{#if without.length > 0}{' '}{s.without(list(without))}{/if}</p>
      {@render comingSoon()}
    {:else if missing && !vault}
      <p>{words[1]}</p>
      {#if byUs}{@render comingSoon()}{:else}{@render registration()}{/if}
    {:else}
      {#if flow.step.at === 'unwelcome'}
        <div class="flex flex-col gap-2" role="alert">
          <p>{s.unwelcome}{#if onown}{' '}{s.unwelcomeAdd}{/if}</p>
          {#if onown}<Button class="h-11 self-start px-4.5" onclick={() => onown(service)}>{t.connectors.add}</Button>{/if}
        </div>
      {/if}
      {#if connector && standing === 'linked'}
        <WhoUses {bots} saved={connector.bots} bind:chosen readonly={!mayChange} />
        {#if service.money}{@render note('wallet', s.moneyAsks)}{/if}
      {:else}
        <p>{words[1]}</p>
      {/if}
      {#if local && !connector && elsewhere}{@render note('shield', programElsewhere(elsewhere, computer.in))}{/if}
      {#if service.middle}{@render note('shield', s.middleWarning(service.name), 'text-red-ink')}{/if}
      {#if vault}{@render registration()}{/if}
      {#if service.enters === 'parts'}
        <section class="flex flex-col gap-2">
          <h3 class="font-semibold">{s.parts}</h3>
          <ul class="flex flex-col gap-2">
            {#each partsOf(service) as part (part.key)}<ServiceCard service={part} standing={standingIn(part, app.settings)} look="row" {onopen} />{/each}
          </ul>
        </section>
      {/if}
      {#if ontalk}<Button class="h-11 self-start px-4.5" onclick={ontalk}>{s.talk(service.name)}</Button>{/if}
      {#if signed}<p class="text-13 text-muted">{service.key === 'google-gmail' ? s.removedInMail : s.removedInAgenda}</p>{/if}
      {#if service.registration === 'google' && standing !== 'off'}
        <p class="text-13 text-muted">{s.revoke} <a class="underline" href="https://myaccount.google.com/permissions" target="_blank" rel="noopener noreferrer">{s.revokeLink}</a></p>
      {/if}
      {#if app.participates}
        <section class="flex flex-col gap-2">
          <h3 class="font-semibold">{s.tryAsking}</h3>
          <ul class="flex flex-col gap-2">
            {#each words.slice(2) as request (request)}
              <li>
                <button type="button" class="flex min-h-12 w-full items-center gap-2.5 rounded-2xl bg-field px-3.5 py-2 text-left" onclick={() => askHelper(app, request, connector?.bots?.[0]?.agentId)}>
                  <span class="min-w-0 flex-1">{request}</span>
                  <Icon name="arrowUp" size={16} class="text-muted" />
                </button>
              </li>
            {/each}
          </ul>
        </section>
      {/if}
      {#if !connector && app.participates && listing !== 'down' && (service.enters === 'browser' || service.enters === 'open' || byKey)}
        {#if byKey}
          {@render note('shield', t.connectors.keyed.onlyLooks, 'text-green-ink')}
        {:else}
          {#if app.manages}
            <section class="flex flex-col gap-2">
              <p class="font-semibold" aria-hidden="true">{s.whose}</p>
              <Segmented label={s.whose} fill options={[{ value: 'mine', label: s.onlyMine }, { value: 'house', label: s.house }]} bind:value={house} />
            </section>
          {/if}
          {@render note('shield', service.enters === 'browser' ? s.signsIn(service.name) : s.opens, 'text-green-ink')}
        {/if}
      {/if}
      {#if aboutShown}
        <div class="flex flex-wrap gap-x-5 font-medium">
          <a class="flex min-h-11 items-center underline" href={service.site} target="_blank" rel="noopener noreferrer">{s.website}</a>
          {#if service.privacy}<a class="flex min-h-11 items-center underline" href={service.privacy} target="_blank" rel="noopener noreferrer">{s.privacy}</a>{/if}
        </div>
      {/if}
      {#if ours && app.settings?.entry.down}<p class="text-13 text-muted" role="status">{t.linking.entryDown}</p>{/if}
      {#if !vault && app.manages && registering}{@render registration()}{/if}
    {/if}
  </div>
</Dialog>
