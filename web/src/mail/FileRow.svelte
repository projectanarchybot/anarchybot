<script lang="ts">
  import type { Snippet } from 'svelte'
  import { fileSize } from '../lib/page-format'
  import { t } from '../lib/page-texts'
  import IconTile from '../ui/IconTile.svelte'
  import { more } from '../ui/moreIcons'
  import { kindOf } from './kinds'

  type Props = {
    name: string
    bytes: number
    /** In place of its kind and weight. */
    note?: string
    /** What can be done with it. */
    end?: Snippet
  }
  let { name, bytes, note, end }: Props = $props()

  const kind = $derived(kindOf(name))
  const said = $derived(t.mailPage.kinds[kind === 'image' || kind === 'pdf' ? kind : 'other'])
</script>

<!-- One file that goes or came with an e-mail. -->
<li class="flex items-center gap-3 rounded-[18px] bg-field py-2 pr-2 pl-3.5">
  <IconTile icon={kind === 'image' ? 'image' : more.fileText} tone={kind === 'image' ? 'blue' : kind === 'pdf' ? 'red' : 'field'} size={28} />
  <span class="flex min-h-11 min-w-0 flex-1 flex-col justify-center">
    <span class="truncate font-medium">{name}</span>
    <span class="text-13 text-muted">{note ?? `${said}, ${fileSize(bytes)}`}</span>
  </span>
  {@render end?.()}
</li>
