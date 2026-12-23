<script lang="ts">
  import type { Approval } from '../lib/protocol'
  import PayForm from './PayForm.svelte'
  import SignInForm from './SignInForm.svelte'

  let { approval }: { approval: Approval } = $props()
</script>

{#if approval.kind === 'pay'}
  <PayForm {approval} />
{:else}
  <SignInForm {approval} />
{/if}
