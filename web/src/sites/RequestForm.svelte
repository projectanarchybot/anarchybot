<script lang="ts">
  import type { Approval } from '../lib/protocol'
  import ConfirmForm from './ConfirmForm.svelte'
  import PayForm from './PayForm.svelte'
  import SignInForm from './SignInForm.svelte'

  let { approval, conversationId }: { approval: Approval; conversationId?: string } = $props()
</script>

{#if approval.kind === 'pay'}
  <PayForm {approval} />
{:else if approval.kind === 'confirm'}
  <ConfirmForm {approval} {conversationId} />
{:else}
  <SignInForm {approval} />
{/if}
