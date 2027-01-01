<script lang="ts">
  import { untrack, type Component, type Snippet } from 'svelte'
  import PlaceRow from '../anywhere/PlaceRow.svelte'
  import { offersSignIn } from '../engines/signIn'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { moneyOf } from '../lib/format'
  import { t } from '../lib/page-texts'
  import type { AiReport, Settings } from '../lib/protocol'
  import Alert from '../ui/Alert.svelte'
  import BrandMark from '../ui/BrandMark.svelte'
  import { markOf } from '../ui/brands'
  import Button from '../ui/Button.svelte'
  import Tag from '../ui/Tag.svelte'
  import AiDialog from './AiDialog.svelte'
  import { AIS, type Ai } from './ais'
  import EnterDialog from './EnterDialog.svelte'
  import InstallBar from './InstallBar.svelte'
  import ItemRow from './ItemRow.svelte'
  import ToolDialog from './ToolDialog.svelte'
  import { followInstall, lookAgain, progressOf, tools } from './tools.svelte'

  /** The rows of the other AIs: `tall` on the first screen, as the rows beside them are there. */
  let { settings, tall = false }: { settings: Settings; tall?: boolean } = $props()

  type Row = { title: string; detail: string; start: Snippet; end?: Snippet; below?: Snippet; onopen?: () => void; tall?: boolean }
  const Line = $derived((tall ? PlaceRow : ItemRow) as Component<Row>)
  const size = $derived(tall ? 'h-11 px-4' : 'h-9 px-3.5 max-mid:h-11')

  /** The other tools of the list that link with one touch. */
  const TOOLS = ['opencode', 'antigravity'] as const

  const app = useApp()
  const installs = new Asking()
  const words = $derived(t.ais)
  const signsIn = $derived(offersSignIn(settings))
  followInstall(app)
  if (untrack(() => signsIn)) void tools.ask(app, { type: 'tools' }).catch(() => {})

  let opened = $state.raw<Ai>()
  let balances = $state<Record<string, AiReport['balance']>>({})
  const linkedTo = (id: string) => settings.providers.find((one) => one.id === id)
  const linkedIds = $derived(AIS.filter((ai) => linkedTo(ai.id)).map((ai) => ai.id).join())
  // What is left is asked when a service gets linked, and when the screen is opened.
  $effect(() => {
    for (const id of linkedIds.split(',').filter(Boolean)) {
      void app.ask({ type: 'aiBalance', id }).then(
        (report) => (balances[id] = report.balance),
        () => {},
      )
    }
  })

  /** The tool whose sign-in waits for its installation, and the ones whose windows are open. */
  let waiting = $state<string>()
  let entering = $state<string>()
  let managing = $state<string>()
  const added = (id: string) => tools.status?.added.find((one) => one.id === id)
  const offered = (id: string) => tools.status?.offers.find((one) => one.id === id)
  const installingOf = (id: string) => (tools.status?.installing?.id === id ? tools.status.installing : undefined)

  $effect(() => {
    if (!waiting) return
    if (installingOf(waiting)?.failed) waiting = undefined
    else if (added(waiting)?.signIn) [entering, waiting] = [waiting, undefined]
  })

  function install(id: string) {
    waiting = id
    void installs.run(() => tools.ask(app, { type: 'installTool', id }))
  }
  function stop() {
    waiting = undefined
    void installs.run(() => tools.ask(app, { type: 'stopInstalling' }))
  }
  function entered() {
    entering = undefined
    lookAgain(app)
  }
</script>

{#snippet connected()}
  <Tag tone="green"><span class="size-1.5 rounded-full bg-green" aria-hidden="true"></span>{t.models.connected}</Tag>
{/snippet}

{#each AIS as ai (ai.id)}
  {const linked = $derived(linkedTo(ai.id))}
  {const left = $derived(balances[ai.id])}
  <Line
    {tall}
    title={ai.name}
    detail={!linked ? words[ai.id] : left ? words.balance(moneyOf(left.amount, left.currency)) : t.services.keyEnding(linked.keyEnd ?? '')}
    onopen={linked ? () => (opened = ai) : undefined}
  >
    {#snippet start()}<BrandMark src={markOf(ai.id)} />{/snippet}
    {#snippet end()}
      {#if linked}
        {@render connected()}
      {:else}
        <Button class={size} aria-label={`${t.otherTools.enter}: ${ai.name}`} onclick={() => (opened = ai)}>{t.otherTools.enter}</Button>
      {/if}
    {/snippet}
  </Line>
{/each}
{#if signsIn}
  {#each TOOLS as id (id)}
    {const tool = $derived(added(id))}
    {const name = $derived(tool?.name ?? offered(id)?.name)}
    {const installing = $derived(installingOf(id))}
    {#if name}
      {#snippet below()}
        {#if installing?.failed}
          <Alert>{t.otherTools.failed[installing.failed]}</Alert>
        {:else if installing}
          <InstallBar {installing} />
        {/if}
      {/snippet}
      <Line
        {tall}
        title={name}
        detail={installing && !installing.failed ? progressOf(installing) : words[id]}
        below={installing ? below : undefined}
        onopen={tool ? () => (managing = id) : undefined}
      >
        {#snippet start()}<BrandMark src={markOf(id)} />{/snippet}
        {#snippet end()}
          {#if installing && !installing.failed}
            <Button look="quiet" class={size} onclick={stop}>{t.otherTools.stop}</Button>
          {:else if tool?.signedIn}
            {@render connected()}
          {:else}
            <Button class={size} aria-label={`${t.otherTools.enter}: ${name}`} onclick={() => (tool ? (entering = id) : install(id))}>
              {installing ? t.otherTools.retry : t.otherTools.enter}
            </Button>
          {/if}
        {/snippet}
      </Line>
    {/if}
  {/each}
{/if}
{#if installs.failure}<li><Alert>{installs.failure}</Alert></li>{/if}
{#if opened}
  <AiDialog ai={opened} linked={linkedTo(opened.id)} balance={balances[opened.id]} onclose={() => (opened = undefined)} />
{/if}
{#if entering}
  <EnterDialog id={entering} engine="acp" name={added(entering)?.name ?? ''} onclose={entered} />
{/if}
{#if managing}
  <ToolDialog id={managing} onclose={() => (managing = undefined)} />
{/if}
