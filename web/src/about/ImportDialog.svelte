<script lang="ts">
  import { SvelteSet } from 'svelte/reactivity'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { latest } from '../lib/latest.svelte'
  import { t } from '../lib/page-texts'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Dialog from '../ui/Dialog.svelte'
  import Field from '../ui/Field.svelte'

  /** `revision` is another one when what waits to be reviewed may have changed. */
  type Props = { revision: string; onclose: () => void }
  let { revision, onclose }: Props = $props()

  const app = useApp()
  const doing = new Asking()
  /** How many are shown before asking for the rest. */
  const AT_FIRST = 4

  const memory = latest(() => {
    void revision
    return () => app.ask({ type: 'memory' })
  })
  /** What was read and waits for a yes, whether now or before the page was left. */
  const waiting = $derived((memory.value?.proposals ?? []).filter((one) => one.origin === 'imported'))
  const reviewing = $derived(waiting.length > 0)

  let pasted = $state('')
  let nothing = $state(false)
  let all = $state(false)
  const left = new SvelteSet<string>()
  const chosen = $derived(waiting.filter((one) => !left.has(one.id)))
  const listed = $derived(all ? waiting : waiting.slice(0, AT_FIRST))

  async function read() {
    nothing = false
    await doing.run(async () => {
      nothing = (await app.ask({ type: 'importMemory', text: pasted })) === 0
    })
  }

  async function keep() {
    const refused = waiting.filter((one) => left.has(one.id))
    const kept = await doing.run(async () => {
      for (const one of refused) await app.ask({ type: 'answerProposal', id: one.id, keep: false })
      await app.ask({ type: 'answerImports', keep: true })
    })
    if (kept) onclose()
  }

  /** Giving up the review lets go of all that was read. */
  function giveUp() {
    if (reviewing) void app.ask({ type: 'answerImports', keep: false }).catch(() => {})
    onclose()
  }
</script>

<Dialog
  title={reviewing ? t.about.whatCame : t.about.bring}
  submitLabel={reviewing ? t.about.keepCount(chosen.length) : t.about.read}
  busy={doing.busy}
  onclose={giveUp}
  onsubmit={() => void (reviewing ? keep() : read())}
>
  <div class="flex flex-col gap-3">
    {#if memory.failure ?? doing.failure}<Alert>{memory.failure ?? doing.failure}</Alert>{/if}
    {#if reviewing}
      <p class="text-13 text-muted">{t.about.found(waiting.length)}</p>
      <ul class="flex flex-col gap-2">
        {#each listed as one (one.id)}
          <li>
            <label class="flex min-h-15 cursor-pointer items-center gap-3 rounded-[18px] bg-field px-3.5 py-2">
              <input
                type="checkbox"
                class="size-5.5 flex-none accent-blue"
                aria-label={t.about.keepThis(one.text)}
                checked={!left.has(one.id)}
                onchange={(event) => (event.currentTarget.checked ? left.delete(one.id) : left.add(one.id))}
              />
              <span class="flex min-w-0 flex-col">
                <span class="font-semibold [overflow-wrap:anywhere]">{one.text}</span>
                <span class="text-13 text-muted">{t.about.subjects[one.subject ?? 'other']}</span>
              </span>
            </label>
          </li>
        {/each}
      </ul>
      {#if listed.length < waiting.length}
        <Button look="quiet" class="h-11 self-start px-4.5" onclick={() => (all = true)}>{t.about.others(waiting.length - listed.length)}</Button>
      {/if}
    {:else}
      <Field label={t.about.paste}>
        {#snippet children(attributes)}
          <textarea class="control min-h-40 py-3 max-mid:text-16" required maxlength="100000" data-autofocus {...attributes} bind:value={pasted}></textarea>
        {/snippet}
      </Field>
      <p class="text-13 text-muted">{t.about.pasteHint}</p>
      {#if nothing}<p class="text-13 text-muted" role="status">{t.about.nothingCame}</p>{/if}
      {#if doing.busy}<p class="text-13 text-muted" role="status">{t.about.reading}</p>{/if}
    {/if}
  </div>
</Dialog>
