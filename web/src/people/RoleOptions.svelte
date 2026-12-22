<script lang="ts">
  import { t } from '../lib/page-texts'
</script>

<!-- The roles that can be given. -->
{#each ['member', 'viewer'] as const as role (role)}
  <option value={role}>{t.people.roles[role]}</option>
{/each}
