<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import { getConsoleAccess } from '../console-access.svelte.ts';
	import ConsolePanel from '../ConsolePanel.svelte';
	import RestrictionList from '../restrictions/RestrictionList.svelte';
	import IdentityList from './IdentityList.svelte';
	import IdentitySearch from './IdentitySearch.svelte';

	const access = getConsoleAccess();
</script>

<ConsolePanel title={m.console_accounts_title()} description={m.console_accounts_description()}>
	<IdentitySearch />
	<IdentityList />
	{#if access.can('accounts.restrict')}
		<RestrictionList />
	{/if}
</ConsolePanel>
