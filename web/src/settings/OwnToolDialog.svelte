<script lang="ts">
  import { untrack } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import type { ToolInfo, ToolTrial } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Dialog from '../ui/Dialog.svelte'
  import Field from '../ui/Field.svelte'
  import Icon from '../ui/Icon.svelte'
  import NameField from '../ui/NameField.svelte'
  import { more } from '../ui/moreIcons'
  import RemoveTool from './RemoveTool.svelte'
  import { tools } from './tools.svelte'

  /** A tool of the person, by the command that opens it. Without a tool, adds one. */
  type Props = { tool?: ToolInfo; onclose: () => void }
  let { tool, onclose }: Props = $props()

  const app = useApp()
  const asking = new Asking()
  const words = $derived(t.otherTools)

  let name = $state(untrack(() => tool?.name ?? ''))
  let command = $state(untrack(() => tool?.command ?? ''))
  let trial = $state.raw<ToolTrial>()

  const seen = $derived.by(() => {
    if (!trial) return undefined
    const { answered, signedIn, asks } = trial
    const said = !answered ? words.trial.silent : !signedIn ? words.trial.signedOut : asks === undefined ? words.trial.answered : asks ? words.trial.asks : words.trial.unasked
    return { good: answered && asks !== false, said }
  })

  async function test() {
    trial = undefined
    await asking.run(async () => (trial = await app.ask({ type: 'tryTool', command: command.trim() })))
  }

  async function save() {
    const question = { type: 'saveTool' as const, id: tool?.id, name: name.trim(), command: command.trim() }
    if (question.name && question.command && (await asking.run(() => tools.ask(app, question)))) onclose()
  }
</script>

<Dialog title={words.own} submitLabel={t.form.save} busy={asking.busy} {onclose} onsubmit={() => void save()}>
  {#snippet middle()}
    <Button class="h-10 px-4.5 max-mid:h-13" aria-busy={asking.busy} onclick={() => void test()}>{words.test}</Button>
  {/snippet}
  <div class="flex flex-col gap-3.5">
    {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
    <NameField bind:value={name} />
    <Field label={words.command}>
      {#snippet children(field)}
        <input class="control h-12 font-mono text-13 max-mid:text-16" autocomplete="off" autocapitalize="off" spellcheck="false" required {...field} bind:value={command} />
        <p class="text-13 text-muted">{words.commandHint}</p>
      {/snippet}
    </Field>
    <p class="flex items-start gap-2 text-13 empty:hidden" role="status">
      {#if seen}<Icon name={seen.good ? 'check' : more.triangleAlert} class={seen.good ? 'flex-none text-green-ink' : 'flex-none text-orange-ink'} />{seen.said}{/if}
    </p>
    {#if tool}<RemoveTool {tool} onremoved={onclose} />{/if}
  </div>
</Dialog>
