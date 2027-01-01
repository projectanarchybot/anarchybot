<script lang="ts">
  import { onMount } from 'svelte'
  import { Proof } from '../anywhere/proof.svelte'
  import ProofNote from '../anywhere/ProofNote.svelte'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { plain } from '../lib/format'
  import { fileSize } from '../lib/page-format'
  import type { MovePlan } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import { CODE_DIGITS } from '../lib/session'
  import Alert from '../ui/Alert.svelte'
  import CodeField from '../ui/CodeField.svelte'
  import Dialog from '../ui/Dialog.svelte'
  import TypedAgain from './TypedAgain.svelte'

  type Props = { onclose: () => void }
  let { onclose }: Props = $props()

  const app = useApp()
  const asking = new Asking()

  let plan = $state.raw<MovePlan>()
  let code = $state('')
  const proof = new Proof(app)
  /** Away from the computer, the file takes a yes before it comes: by the account, or by the code. */
  const byAccount = $derived(plan?.needsCode === true && proof.byAccount)

  onMount(() => void asking.run(async () => (plan = await app.ask({ type: 'exportPlan' }))))

  const notes = $derived(plan === undefined ? [] : [
    plan.rebuilt > 0 && t.move.rebuilt(plan.rebuilt),
    plan.links > 0 && t.move.links(plan.links),
    plan.unreadable > 0 && t.move.unreadable(plan.unreadable),
    t.move.accounts,
  ].filter((note) => note !== false))

  async function download() {
    if (byAccount) return void asking.run(() => proof.go({ type: 'export' }))
    if (plan === undefined || (plan.needsCode && code.length !== CODE_DIGITS)) return
    const typed = plan.needsCode ? { code } : {}
    // The browser takes it from there: the answer is a file, and the page stays.
    const done = await asking.run(async () => location.assign(await app.ask({ type: 'export', ...typed })))
    if (done) onclose()
  }
</script>

<Dialog title={t.move.title} submitLabel={byAccount ? t.places.prove : t.move.download} busy={asking.busy || proof.offline} {onclose} onsubmit={() => void download()}>
  <div class="flex flex-col gap-4 text-13">
    {#if plan}
      <p class="text-16 font-semibold">{t.move.size(plain(plan.files), fileSize(plan.bytes))}</p>
      <ul class="flex max-h-40 flex-col gap-1 overflow-y-auto">
        {#each plan.folders as folder (folder.to)}
          <li class="[overflow-wrap:anywhere]">
            <code class="font-mono">{folder.from}</code>
            {#if folder.carried !== 'whole'}<span class="text-muted">: {t.move.empty[folder.carried]}</span>{/if}
          </li>
        {/each}
      </ul>
      <ul class="flex flex-col gap-1 text-muted">
        {#each notes as note (note)}<li>{note}</li>{/each}
      </ul>
      <TypedAgain again={plan.typedAgain} />
      <p>{t.move.careful}</p>
      {#if byAccount}
        <ProofNote {proof} />
      {:else if plan.needsCode}
        <p class="text-muted">{t.move.askCode}</p>
        <CodeField bind:code />
      {/if}
    {:else if !asking.failure}
      <p role="status">{t.move.reading}</p>
    {/if}
    {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
  </div>
</Dialog>
