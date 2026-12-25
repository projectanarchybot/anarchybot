<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { latest } from '../lib/latest.svelte'
  import { longDay } from '../lib/page-format'
  import type { SkillExample } from '../lib/protocol'
  import { newId } from '../lib/route'
  import { t } from '../lib/page-texts'
  import Alert from '../ui/Alert.svelte'
  import Dialog from '../ui/Dialog.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import RowMenu from '../ui/RowMenu.svelte'

  /** `revision` asks again when the skills change. */
  type Props = { skillId: string; revision: number | undefined }
  let { skillId, revision }: Props = $props()

  const app = useApp()
  const asking = new Asking()

  const loaded = latest(() => {
    void revision
    const id = skillId
    return () => app.ask({ type: 'skillExamples', skillId: id })
  })

  /** What is being written, while the dialog is open. */
  let request = $state<string>()

  const dated = ({ at, conversationId }: SkillExample) => (conversationId ? t.skills.exampleFrom(longDay(at)) : t.skills.exampleWritten(longDay(at)))

  function open() {
    asking.failure = undefined
    request = ''
  }

  const keep = () =>
    void asking.run(async () => {
      if (!request?.trim()) return
      await app.ask({ type: 'keepExample', id: newId(), skillId, asked: request })
      request = undefined
    })
</script>

<section class="flex flex-col gap-2 rounded-[22px] border border-line p-4" aria-label={t.skills.examples}>
  <div class="flex items-center gap-3">
    <IconTile icon="listChecks" tone="green" size={32} />
    <h3 class="min-w-0 flex-1 text-16 font-semibold">{t.skills.examples}</h3>
    {#if app.participates}<IconButton icon="plus" label={t.skills.addExample} look="field" size={36} iconSize={16} onclick={open} />{/if}
  </div>
  {#if loaded.failure}<Alert>{loaded.failure}</Alert>{/if}
  {#if asking.failure && request === undefined}<Alert>{asking.failure}</Alert>{/if}
  <ul class="flex flex-col">
    {#each loaded.value ?? [] as example (example.id)}
      <li class="flex min-h-14 items-center gap-3">
        <span class="flex min-w-0 flex-1 flex-col">
          <span class="truncate font-medium">{example.title}</span>
          <span class="truncate text-13 text-muted">{dated(example)}</span>
        </span>
        {#if app.participates}
          <RowMenu
            label={t.skills.exampleMore(example.title)}
            items={[{ name: t.skills.removeExample, icon: 'trash', danger: true, chosen: () => void asking.run(() => app.ask({ type: 'removeExample', id: example.id })) }]}
          />
        {/if}
      </li>
    {/each}
  </ul>
  <p class="text-13 text-muted">{t.skills.examplesHint}</p>
</section>

{#if request !== undefined}
  <Dialog title={t.skills.addExample} submitLabel={t.skills.keepExample} busy={asking.busy} onclose={() => (request = undefined)} onsubmit={keep}>
    <div class="flex flex-col gap-3">
      <label class="flex flex-col gap-2 font-medium">
        {t.skills.exampleRequest}
        <textarea class="control min-h-32 resize-y py-3.5 font-normal max-mid:text-16" required maxlength={8000} bind:value={request}></textarea>
      </label>
      {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
    </div>
  </Dialog>
{/if}
