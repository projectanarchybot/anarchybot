<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { t } from '../lib/page-texts'
  import Confirm from './Confirm.svelte'

  /** `dirty`: there is something on the screen that was not saved. */
  type Props = { dirty: boolean }
  let { dirty }: Props = $props()

  const app = useApp()

  /** Goes where the person was heading, once they agree to lose what was not saved. */
  let leave = $state.raw<() => void>()

  $effect(() => {
    if (dirty) return app.holdLeaving((go) => (leave = go))
  })
</script>

<svelte:window onbeforeunload={(event) => dirty && event.preventDefault()} />

{#if leave}
  <Confirm
    icon="trash"
    title={t.form.discardTitle}
    text={t.form.discardText}
    confirmLabel={t.form.discard}
    cancelLabel={t.form.keepEditing}
    onconfirm={() => leave?.()}
    oncancel={() => (leave = undefined)}
  />
{/if}
