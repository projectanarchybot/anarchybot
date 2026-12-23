<script lang="ts">
  import type { NamedRole } from '../lib/protocol'
  import { t } from '../lib/page-texts'

  /** `named` are offered to who is already in, with the administrator; an invitation gives neither. */
  let { named }: { named?: NamedRole[] } = $props()
</script>

<!-- The roles that can be given. -->
{#each named ? (['admin', 'member', 'viewer'] as const) : (['member', 'viewer'] as const) as role (role)}
  <option value={role}>{t.people.roles[role]}</option>
{/each}
{#each named ?? [] as one (one.id)}
  <option value="role:{one.id}">{one.name}</option>
{/each}
