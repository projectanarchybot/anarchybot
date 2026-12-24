<script lang="ts">
  import type { Snippet } from 'svelte'
  import Switch from './Switch.svelte'

  type Props = {
    /** Drawn before the words. */
    lead?: Snippet
    name: string
    help?: string
    disabled?: boolean
    /** Taller, with a stronger name, as the apps of a bot. */
    roomy?: boolean
    /** The help is a sentence to read, as under a field. */
    largerHelp?: boolean
    /** The help says what is wrong. */
    wrong?: boolean
    get: () => boolean
    set: (on: boolean) => void
  }
  let { lead, name, help, disabled = false, roomy = false, largerHelp = false, wrong = false, get, set }: Props = $props()
</script>

<!-- The whole line turns the switch, so a finger has room. -->
<label class={['flex cursor-pointer items-center gap-3', roomy ? 'min-h-15' : 'min-h-12']}>
  {@render lead?.()}
  <span class="flex min-w-0 flex-1 flex-col">
    <span class={['leading-5', roomy ? 'font-semibold' : 'font-medium']}>{name}</span>
    {#if help !== undefined}<span class={[wrong ? 'text-red-ink' : 'text-muted', roomy || largerHelp ? 'text-13' : 'text-12']}>{help}</span>{/if}
  </span>
  <Switch {disabled} bind:checked={get, set} />
</label>
