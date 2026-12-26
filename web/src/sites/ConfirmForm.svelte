<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { t } from '../lib/page-texts'
  import type { Answer, Approval } from '../lib/protocol'
  import { browserHref } from '../lib/route'
  import ActionButton from '../ui/ActionButton.svelte'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import HoldButton from '../ui/HoldButton.svelte'
  import PageDialog from './PageDialog.svelte'

  /** The last button of something: what was filled in is read before it is pressed. */
  let { approval, conversationId }: { approval: Approval; conversationId?: string } = $props()

  const app = useApp()
  const asking = new Asking()
  let sent = $state<Answer>()
  let looking = $state(false)

  /** A line for each thing filled in, as "name: value". */
  const rows = $derived(
    (approval.command ?? '')
      .split('\n')
      .filter(Boolean)
      .map((line) => {
        const [label, ...rest] = line.split(': ')
        return { label, value: rest.join(': ') }
      }),
  )
  const answered = $derived(approval.answer !== undefined || sent !== undefined)
  const phase = $derived(approval.answer === 'once' ? 'done' : sent === 'once' ? 'busy' : 'idle')
  /** Only for the words shown while the button is held: what it takes is told by the server. */
  const pays = $derived(/^(pag|pay|compr|buy)/i.test(approval.target))

  async function reply(answer: Answer) {
    if (answered) return
    sent = answer
    if (!(await asking.run(() => app.ask({ type: 'answer', approvalId: approval.id, answer })))) sent = undefined
  }
</script>

{#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
{#if rows.length > 0}
  <dl class="rounded-2xl bg-field px-4 py-1.5">
    {#each rows as row, at (at)}
      <div class="flex min-h-9 items-center gap-2 py-1">
        <dt class="w-22.5 flex-none text-muted">{row.label}</dt>
        <dd class="min-w-0 flex-1 font-medium [overflow-wrap:anywhere]">{row.value}</dd>
      </div>
    {/each}
  </dl>
{/if}
<div class="flex flex-wrap items-center gap-2">
  {#if approval.weight === 'hold'}
    <HoldButton label={t.hold.button(approval.target.toLocaleLowerCase(t.language))} working={pays ? t.hold.paying : t.hold.authorizing} busyLabel={t.sendingAnswer} doneLabel={t.answers.once} {phase} class="h-11 px-1" onheld={() => reply('once')} />
  {:else}
    <ActionButton label={approval.target} busyLabel={t.sendingAnswer} doneLabel={t.answers.once} {phase} class="h-11 px-4.5" onclick={() => reply('once')} />
  {/if}
  <Button class="h-11 px-4.5" onclick={() => (looking = true)}>{t.confirm.see}</Button>
  <span class="flex-1"></span>
  <Button look="quiet" class="h-11 px-2.5" data-safe inert={answered} onclick={() => reply('refuse')}>
    {t.confirm.no(approval.target.toLocaleLowerCase(t.language))}
  </Button>
</div>

{#if looking}
  <PageDialog {approval} browser={browserHref(conversationId ?? app.currentId ?? '')} onclose={() => (looking = false)} />
{/if}
