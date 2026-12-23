<script lang="ts">
  import Icon from './Icon.svelte'

  type Props = { label: string; value: string; class?: string }
  let { label, value = $bindable(), class: extra }: Props = $props()
</script>

<label class={['flex h-11 items-center gap-2.5 rounded-full border border-outline px-4 text-muted', extra]}>
  <Icon name="search" size={17} />
  <input class="min-w-0 flex-1 bg-transparent text-ink outline-none placeholder:text-muted max-mid:text-16" type="search" aria-label={label} placeholder={label} bind:value />
</label>
