<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { COLORS } from '../lib/agents'
  import { Asking } from '../lib/asking.svelte'
  import { wholeFolder } from '../lib/folders'
  import type { FoundSkill } from '../lib/protocol'
  import { why } from '../lib/refusal'
  import { newId } from '../lib/route'
  import { t } from '../lib/page-texts'
  import FolderField from '../projects/FolderField.svelte'
  import FromFile from '../sharing/FromFile.svelte'
  import Alert from '../ui/Alert.svelte'
  import Dialog from '../ui/Dialog.svelte'

  type Props = { onclose: () => void }
  let { onclose }: Props = $props()

  const app = useApp()
  const asking = new Asking()

  let path = $state('~/')
  let refused = $state<string>()
  /** What the folder has, once looked at. */
  let found = $state.raw<FoundSkill[]>()
  let chosen = $state<string[]>([])
  let failures = $state.raw<string[]>([])

  async function look() {
    refused = undefined
    try {
      found = await app.ask({ type: 'skillFolder', path: wholeFolder(path) })
      chosen = found.filter((one) => !one.problem).map((one) => one.folder)
    } catch (error) {
      refused = why(error)
    }
  }

  /** Each one is a new skill that nobody uses yet: who does is chosen afterwards. */
  async function bring() {
    const kept: FoundSkill[] = []
    const failed: string[] = []
    for (const [index, one] of (found ?? []).entries()) {
      if (!chosen.includes(one.folder)) {
        kept.push(one)
        continue
      }
      const { name, about, text } = one
      const skill = { id: newId(), name, about, text, icon: 'book' as const, color: COLORS[index % COLORS.length] ?? 'blue', version: 0, agentIds: [] }
      try {
        const files = one.files.length > 0 ? (await app.ask({ type: 'skillFolderFiles', path: one.at })).map((file) => file.id) : []
        await app.ask({ type: 'putSkill', skill: { ...skill, files } })
      } catch (error) {
        kept.push(one)
        failed.push(t.skills.importFailed(name, why(error)))
      }
    }
    if (failed.length === 0) return onclose()
    found = kept
    failures = failed
  }

  function submit() {
    failures = []
    if (!found) void asking.run(look)
    else if (chosen.length > 0) void asking.run(bring)
  }
</script>

<Dialog
  title={t.skills.importTitle}
  submitLabel={found ? t.skills.importBring(chosen.length) : t.skills.importLook}
  busy={asking.busy}
  {onclose}
  onsubmit={submit}
>
  <!-- A skill that came in a file is read whole, like a bot that did. -->
  {#snippet aside()}<FromFile ondone={onclose} />{/snippet}
  <div class="flex flex-col gap-3">
    <FolderField
      bind:path={
        () => path,
        (typed) => {
          path = typed
          found = undefined
        }
      }
      bind:refused
      label={t.skills.importPath}
      note={t.skills.importNote}
    />
    {#each failures as failure (failure)}<Alert>{failure}</Alert>{/each}
    {#if found?.length === 0}<p role="status">{t.skills.importNothing}</p>{/if}
    {#if found && found.length > 0}
      <ul class="flex flex-col gap-1">
        {#each found as one (one.folder)}
          <li>
            <label class="flex min-h-11 cursor-pointer items-start gap-3 py-1.5">
              <input type="checkbox" class="mt-1 size-4 flex-none accent-blue" value={one.folder} disabled={one.problem !== undefined} bind:group={chosen} />
              <span class="flex min-w-0 flex-col">
                <span class="font-medium [overflow-wrap:anywhere]">{one.name || one.folder || path}</span>
                {#if one.about}<span class="text-13 text-muted [overflow-wrap:anywhere]">{one.about}</span>{/if}
                {#if one.problem}<span class="text-13 text-red-ink">{t.skills.problems[one.problem]}</span>{/if}
                {#if one.ignored > 0}<span class="text-12 text-muted">{t.skills.importIgnored(one.ignored)}</span>{/if}
              </span>
            </label>
          </li>
        {/each}
      </ul>
    {/if}
  </div>
</Dialog>
