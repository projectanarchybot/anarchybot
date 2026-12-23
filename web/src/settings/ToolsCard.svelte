<script lang="ts">
  import { untrack } from 'svelte'
  import { narrow, useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import type { ToolInfo, ToolOffer } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import Tag from '../ui/Tag.svelte'
  import Row from '../things/Row.svelte'
  import ConsentDialog from './ConsentDialog.svelte'
  import InstallDialog from './InstallDialog.svelte'
  import OwnToolDialog from './OwnToolDialog.svelte'
  import PickToolDialog from './PickToolDialog.svelte'
  import SettingsCard from './SettingsCard.svelte'
  import ToolDialog from './ToolDialog.svelte'
  import { tools } from './tools.svelte'

  type Props = { wanted: boolean }
  let { wanted }: Props = $props()

  /** How often the server is asked how an installation goes. */
  const EVERY_MS = 700

  const app = useApp()
  const asking = new Asking()
  const words = $derived(t.otherTools)
  const status = $derived(tools.status)
  const installing = $derived(status?.installing)

  let picking = $state(false)
  /** What waits for a yes before it is downloaded: one of the list, new or newer. */
  let consent = $state.raw<ToolOffer | ToolInfo>()
  /** The id of the tool whose installation is on screen. */
  let watched = $state<string>()
  /** A tool of the person on the dialog: `new` to add one. */
  let own = $state.raw<ToolInfo | 'new'>()
  let opened = $state<string>()

  const look = () => void asking.run(() => tools.ask(app, { type: 'tools', look: true }))

  // Asked when the card is shown, and again when a tool gets ready or goes.
  $effect(() => {
    void app.workspace?.models.tools
    untrack(look)
  })

  $effect(() => {
    if (!installing || installing.failed) return
    // Each answer brings the next question.
    void status
    const timer = setTimeout(() => void tools.ask(app, { type: 'tools' }).catch(() => {}), EVERY_MS)
    return () => clearTimeout(timer)
  })

  function open(tool: ToolInfo) {
    if (tool.command === undefined) opened = tool.id
    else own = tool
  }

  function detail(tool: ToolInfo): string {
    if (tool.newer) return words.newer(tool.newer.version)
    if (tool.unasked) return words.unasked
    if (!tool.signedIn) return words.signedOut
    return tool.version ? words.version(tool.version) : (tool.command ?? '')
  }

  function yes(one: ToolOffer | ToolInfo) {
    consent = undefined
    const type = 'bytes' in one ? 'installTool' : 'updateTool'
    void asking.run(async () => {
      await tools.ask(app, { type, id: one.id })
      // Watched only once it is under way, or an update would seem over before it began.
      watched = one.id
    })
  }
</script>

<SettingsCard group="ferramentas" {wanted}>
  {#snippet action()}
    <IconButton icon="plus" label={words.add} look="field" size={narrow.current ? 44 : 36} iconSize={16} onclick={() => (picking = true)} />
  {/snippet}
  {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
  {#if status && status.added.length === 0 && !installing}<p class="text-13 text-muted">{words.none}</p>{/if}
  <ul class="flex flex-col gap-3">
    {#each status?.added ?? [] as tool (tool.id)}
      <li>
        <Row view={{ lead: { icon: 'squareTerminal', tone: 'violet' }, title: tool.name, sub: detail(tool) }} onopen={() => open(tool)}>
          {#snippet end()}
            {#if tool.newer}
              <Button class="h-11 px-4" onclick={() => (consent = tool)}>{words.update}</Button>
            {:else if tool.signIn}
              <Button class="h-11 px-4" onclick={() => (opened = tool.id)}>{words.enter}</Button>
            {:else if tool.signedIn && !tool.unasked}
              <Tag tone="green"><span class="size-1.5 rounded-full bg-green" aria-hidden="true"></span>{words.ready}</Tag>
            {/if}
          {/snippet}
        </Row>
      </li>
    {/each}
    {#if installing && watched !== installing.id}
      <li>
        <Row
          view={{ lead: { icon: 'squareTerminal', tone: 'violet' }, title: installing.name, sub: installing.failed ? words.failed[installing.failed] : words.installing(installing.name) }}
          onopen={() => (watched = installing.id)}
        />
      </li>
    {/if}
  </ul>
  <p class="text-13 text-muted">{words.note}</p>
</SettingsCard>

{#if picking && status}
  <PickToolDialog
    offers={status.offers}
    ownAllowed={status.ownAllowed}
    oninstall={(offer) => {
      picking = false
      consent = offer
    }}
    onown={() => {
      picking = false
      own = 'new'
    }}
    onclose={() => (picking = false)}
  />
{/if}
{#if consent}
  <ConsentDialog tool={consent} onyes={yes} onclose={() => (consent = undefined)} />
{/if}
{#if watched}
  <InstallDialog id={watched} onclose={() => (watched = undefined)} />
{/if}
{#if own}
  <OwnToolDialog tool={own === 'new' ? undefined : own} onclose={() => (own = undefined)} />
{/if}
{#if opened}
  <ToolDialog id={opened} onclose={() => (opened = undefined)} />
{/if}
