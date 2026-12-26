<script lang="ts">
  import { t } from '../lib/page-texts'
  import EraseAccount from './EraseAccount.svelte'
  import SettingsCard from './SettingsCard.svelte'

  /** Leaving this server for good, with what that takes and what stays. */
</script>

<SettingsCard group="conta">
  <p class="text-13 text-muted">{t.account.erased}</p>
  <p class="text-13 text-muted">{t.account.kept}</p>
  <EraseAccount class="h-10 w-full px-4.5 max-mid:h-11" />
</SettingsCard>
