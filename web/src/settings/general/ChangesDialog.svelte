<script lang="ts">
  import { t } from '../../lib/page-texts'
  import type { AgentColor, ChangeNote, ProgramState } from '../../lib/protocol'
  import { t as first } from '../../lib/texts'
  import Alert from '../../ui/Alert.svelte'
  import Dialog from '../../ui/Dialog.svelte'
  import Icon from '../../ui/Icon.svelte'
  import type { IconSource } from '../../ui/icons'
  import { more } from '../../ui/moreIcons'
  import type { GeneralSettings } from './general.svelte'

  type Props = { general: GeneralSettings; program: ProgramState; changes: NonNullable<ProgramState['changes']>; onclose: () => void }
  let { general, program, changes, onclose }: Props = $props()

  /** The drawings and colours a release may name for each thing it brought. */
  const drawn: Record<ChangeNote['icon'], [IconSource, AgentColor | 'red']> = {
    bell: [more.bell, 'orange'],
    calendar: ['calendar', 'red'],
    chat: ['messageCircle', 'blue'],
    clock: ['clock', 'blue'],
    file: [more.fileText, 'orange'],
    folder: ['folder', 'yellow'],
    globe: ['globe', 'blue'],
    image: ['image', 'pink'],
    lock: [more.lock, 'green'],
    mail: ['mail', 'blue'],
    mic: ['mic', 'violet'],
    phone: [more.phone, 'green'],
    shield: ['shield', 'green'],
    users: ['users', 'violet'],
    other: ['sparkle', 'violet'],
  }

  /** Of a version that can still be taken, and not of the one that runs. */
  const newer = $derived(changes.version !== program.version)
  const portuguese = first.language.startsWith('pt')
  const ours = $derived(portuguese ? changes.pt : changes.en)
  // Words in one language are better than none.
  const notes = $derived(ours.length > 0 ? ours : portuguese ? changes.en : changes.pt)

  async function update() {
    if (await general.change({ type: 'updateProgram' })) onclose()
  }
</script>

<Dialog
  title={t.general.changedIn(changes.version)}
  width={420}
  submitLabel={newer ? t.general.update : undefined}
  cancelLabel={newer ? t.general.notNow : t.close}
  busy={program.busy !== undefined}
  dimmed
  onsubmit={() => void update()}
  {onclose}
>
  <div class="flex flex-col gap-4">
    {#if general.asking.failure}<Alert>{general.asking.failure}</Alert>{/if}
    <ul class="flex flex-col gap-4">
      {#each notes as note, at (at)}
        {const [name, color] = $derived(drawn[note.icon] ?? drawn.other)}
        <li class="flex items-start gap-3">
          <Icon {name} {color} size={32} />
          <div class="min-w-0 flex-1 [overflow-wrap:anywhere]">
            <p class="text-14 leading-5 font-semibold">{note.title}</p>
            <p class="text-13 leading-[19px] text-muted">{note.text}</p>
          </div>
        </li>
      {/each}
    </ul>
  </div>
</Dialog>
