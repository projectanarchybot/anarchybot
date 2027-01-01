<!-- What a table of an answer is taken away with. -->
<script lang="ts">
  import { copy } from '../lib/clipboard'
  import { downloadSheet } from '../lib/download'
  import type { Cell } from '../lib/markdown-blocks'
  import { tableCsv, tableText } from '../lib/markdown-text'
  import { t } from '../lib/page-texts'
  import Button from './Button.svelte'
  import Icon from './Icon.svelte'
  import { more } from './moreIcons'

  let { header, rows }: { header: Cell[]; rows: Cell[][] } = $props()

  let copied = $state(false)

  async function copyTable() {
    copied = await copy(tableText(header, rows))
  }

  function save() {
    const decimalComma = new Intl.NumberFormat(document.documentElement.lang || undefined).format(1.5).includes(',')
    downloadSheet(t.conversing.table, tableCsv(header, rows, decimalComma ? ';' : ','))
  }
</script>

<Button class="flex h-11 items-center gap-2 px-4" onclick={copyTable}>
  <Icon name={more.copy} size={16} />
  <span aria-live="polite">{copied ? t.conversing.copied : t.conversing.copy}</span>
</Button>
<Button class="flex h-11 items-center gap-2 px-4" onclick={save}>
  <Icon name={more.download} size={16} />
  {t.conversing.download}
</Button>
