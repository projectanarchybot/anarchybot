<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { t } from '../lib/page-texts'
  import PasswordDialog from '../sites/PasswordDialog.svelte'
  import Button from '../ui/Button.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import { more } from '../ui/moreIcons'
  import type { Held } from './held.svelte'

  let { held }: { held: Held } = $props()

  const app = useApp()
  const id = $props.id()
  let keeping = $state(false)
</script>

<!-- Said before anything goes: the focus starts on the way that sends nothing. -->
<div class="mb-2 flex flex-col gap-3 rounded-[20px] bg-orange-soft p-4 text-left" role="alertdialog" aria-labelledby="{id}-title" aria-describedby="{id}-text">
  <div class="flex items-center gap-3">
    <IconTile icon={more.key} tone="orange" />
    <div class="min-w-0">
      <p class="font-semibold" id="{id}-title">{t.spotted.title}</p>
      <p class="text-13 text-muted" id="{id}-text">{t.spotted.text}</p>
    </div>
  </div>
  <div class="flex flex-wrap gap-2">
    {#if app.participates}<Button look="strong" class="h-11 px-4.5" onclick={() => (keeping = true)}>{t.spotted.keep}</Button>{/if}
    <Button look="quiet" class="h-11 px-3" onclick={() => held.anyway()}>{t.spotted.anyway}</Button>
    <Button look="quiet" class="h-11 px-3" {@attach (button: HTMLElement) => button.focus()} onclick={() => held.cancel()}>{t.cancel}</Button>
  </div>
</div>

{#if keeping}
  <PasswordDialog written={held.secret} onkept={() => held.without(t.spotted.kept)} onclose={() => (keeping = false)} />
{/if}
