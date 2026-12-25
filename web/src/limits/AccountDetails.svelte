<script lang="ts">
  import { t } from '../lib/page-texts'
  import type { AccountLimit } from '../lib/protocol'
  import Button from '../ui/Button.svelte'
  import TitledModal from '../ui/TitledModal.svelte'
  import AccountCard from './AccountCard.svelte'
  import { nameOf } from './limits'

  /** All there is of one account or service, which its line in the list has no room for. */
  type Props = { account: AccountLimit; onclose: () => void; onuse: (id: string) => void; onchange: (id: string) => void }
  let { account, onclose, onuse, onchange }: Props = $props()
</script>

<TitledModal title={nameOf(account)} {onclose}>
  <AccountCard {account} {onuse} />
  {#if account.windows.length > 0}
    <p class="flex items-center gap-2.5 text-13 leading-[18px] text-muted">
      <span class="h-4.5 w-[3px] flex-none rounded-full bg-ink" aria-hidden="true"></span>{t.limits.legend}
    </p>
  {/if}
  <div class="flex justify-end gap-2.5">
    {#if account.engine && !account.included}
      <Button class="h-11 px-4.5" onclick={() => onchange(account.id)}>{t.limits.change}</Button>
    {/if}
    <Button class="h-11 px-4.5" onclick={onclose}>{t.close}</Button>
  </div>
</TitledModal>
