<script lang="ts">
  import { untrack } from 'svelte'
  import { SvelteSet } from 'svelte/reactivity'
  import ModelChoice from '../../agents/ModelChoice.svelte'
  import { t } from '../../lib/page-texts'
  import type { BotDefaults, BotWay, BotWays, FileUse, Workspace } from '../../lib/protocol'
  import Alert from '../../ui/Alert.svelte'
  import Bot from '../../ui/Bot.svelte'
  import Button from '../../ui/Button.svelte'
  import Dialog from '../../ui/Dialog.svelte'
  import Segmented from '../../ui/Segmented.svelte'
  import type { GeneralSettings } from './general.svelte'

  type Props = { general: GeneralSettings; defaults: BotDefaults; workspace: Workspace; way: BotWay['way']; onclose: () => void }
  let { general, defaults, workspace, way, onclose }: Props = $props()

  /** From the least to the most. Acting without asking is chosen for one bot at a time. */
  const RANK: FileUse[] = ['none', 'read', 'careful', 'ask', 'act']
  const fileOptions = (['ask', 'read', 'none'] as const).map((value) => ({ value, label: t.general.fileUses[value] }))
  const webOptions = [
    { value: 'yes', label: t.general.yes },
    { value: 'no', label: t.general.no },
  ]
  const titles = { account: t.general.account, web: t.general.web, files: t.general.files }

  // What the dialog opened with: what changes meanwhile does not move what the person is picking.
  const current: BotWays = untrack(() => $state.snapshot(defaults.current))
  let engine = $state(current.account.engine)
  let model = $state(current.account.model)
  let web = $state(current.web ? 'yes' : 'no')
  // What is chosen for one bot at a time shows as asking, which gives no bot more on its own.
  let files = $state<FileUse>(current.files === 'act' || current.files === 'careful' ? 'ask' : current.files)
  const marked = new SvelteSet<string>()

  const picked = $derived<BotWay>(
    way === 'account' ? { way, value: { engine, model } } : way === 'web' ? { way, value: web === 'yes' } : { way, value: files },
  )

  /** One thing of a bot, as it compares with another. */
  const written = (ways: BotWays) => (way === 'account' ? `${ways.account.engine} ${ways.account.model}` : String(ways[way]))
  const target = $derived(written({ ...current, [picked.way]: picked.value }))
  /** Giving more than there was is chosen bot by bot. */
  const looser = $derived(
    (picked.way === 'web' && picked.value && !current.web) || (picked.way === 'files' && RANK.indexOf(picked.value) > RANK.indexOf(current.files)),
  )
  const followers = $derived(
    looser || target === written(current) ? [] : defaults.bots.filter((bot) => written(bot) === written(current)),
  )
  const others = $derived(defaults.bots.filter((bot) => written(bot) !== target && !followers.includes(bot)))
  const count = $derived(followers.length + others.filter((bot) => marked.has(bot.agentId)).length)

  function says(bot: BotWays): string {
    if (way === 'web') return bot.web ? t.general.yes : t.general.no
    return way === 'files' ? t.general.fileUses[bot.files] : bot.account.model
  }

  async function save() {
    const agents = others.filter((bot) => marked.has(bot.agentId)).map((bot) => bot.agentId)
    if (await general.change({ type: 'setBotDefault', agents, ...picked })) onclose()
  }

  function mark(id: string) {
    if (!marked.delete(id)) marked.add(id)
  }
</script>

<Dialog
  title={titles[way]}
  submitLabel={count > 0 ? t.general.change(count) : t.form.save}
  busy={general.asking.busy}
  {onclose}
  onsubmit={() => void save()}
>
  <div class="flex flex-col gap-3.5">
    {#if general.asking.failure}<Alert>{general.asking.failure}</Alert>{/if}
    {#if way === 'account'}
      <ModelChoice {workspace} bind:engine bind:model />
    {:else if way === 'web'}
      <Segmented label={titles.web} fill options={webOptions} bind:value={web} />
    {:else}
      <Segmented label={titles.files} fill options={fileOptions} bind:value={files} />
    {/if}
    <p class="text-15 text-muted">
      {#if looser}
        {t.general.loosening}
      {:else}
        {#if followers.length > 0}{t.general.changeNow(followers.length)}{/if}
        {#if others.length > 0}{t.general.ownWay}{/if}
      {/if}
    </p>
    <ul class="flex flex-col">
      {#each others as bot (bot.agentId)}
        {const agent = $derived(general.app.agent(bot.agentId))}
        <li class="flex h-13 items-center gap-3">
          <Bot {agent} size={32} />
          <span class="min-w-0 flex-1">
            <span class="block truncate leading-5 font-semibold">{agent.name}</span>
            <span class="block truncate text-13 text-muted">{says(bot)}</span>
          </span>
          <Button
            look={marked.has(bot.agentId) ? 'strong' : 'quiet'}
            class="h-11 px-3"
            aria-pressed={marked.has(bot.agentId)}
            aria-label={t.general.matchNamed(agent.name)}
            onclick={() => mark(bot.agentId)}
          >
            {t.general.match}
          </Button>
        </li>
      {/each}
    </ul>
  </div>
</Dialog>
