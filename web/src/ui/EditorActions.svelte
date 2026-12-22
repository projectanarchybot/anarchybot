<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { t } from '../lib/page-texts'
  import Button from './Button.svelte'
  import Confirm from './Confirm.svelte'
  import Unsaved from './Unsaved.svelte'

  /** The end of a form that writes something: remove what there is, cancel, save. */
  type Props = {
    dirty: boolean
    busy: boolean
    /** Absent for something new, which there is nothing to remove of. */
    removal?: { title: string; text: string; confirmLabel: string }
    onremove: () => void
    oncancel: () => void
  }
  let { dirty, busy, removal, onremove, oncancel }: Props = $props()

  const app = useApp()
  let removing = $state(false)
</script>

{#if app.participates}
  <div class="flex flex-none items-center gap-2">
    {#if removal}<Button look="quiet" onclick={() => (removing = true)}>{t.remove}</Button>{/if}
    <span class="flex-1"></span>
    <Button onclick={oncancel}>{t.cancel}</Button>
    <Button look="strong" type="submit" aria-busy={busy}>{t.form.save}</Button>
  </div>
{/if}

<Unsaved {dirty} />
{#if removing && removal}
  <Confirm
    icon="trash"
    {...removal}
    onconfirm={() => {
      removing = false
      onremove()
    }}
    oncancel={() => (removing = false)}
  />
{/if}
