<script lang="ts">
  import Button from './Button.svelte'
  import Confirm from './Confirm.svelte'

  type Props = {
    label: string
    /** What is asked before it is done. */
    title: string
    text: string
    confirmLabel?: string
    class?: string
    onremove: () => void
  }
  let { label, title, text, confirmLabel = label, class: extra = 'h-9 px-3.5 max-mid:h-11', onremove }: Props = $props()

  let asking = $state(false)
</script>

<Button look="danger" class={extra} onclick={() => (asking = true)}>{label}</Button>
{#if asking}
  <Confirm
    icon="trash"
    {title}
    {text}
    {confirmLabel}
    onconfirm={() => {
      asking = false
      onremove()
    }}
    oncancel={() => (asking = false)}
  />
{/if}
