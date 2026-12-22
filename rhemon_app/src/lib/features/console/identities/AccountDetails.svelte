<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { onMount } from 'svelte';
	import { resolve } from '$app/paths';
	import type { ApiFailure } from '#lib/api/client.ts';
	import LoadFailure from '#lib/features/account-settings/LoadFailure.svelte';
	import { describeSettingsFailure } from '#lib/features/account-settings/failures.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { NOT_FOUND_STATUS } from '../action-outcome.ts';
	import { getConsoleAccess } from '../console-access.svelte.ts';
	import IdentityAdmission from '../admissions/IdentityAdmission.svelte';
	import ConsolePanel from '../ConsolePanel.svelte';
	import IdentityRestrictions from '../restrictions/IdentityRestrictions.svelte';
	import IdentityRoles from '../roles/IdentityRoles.svelte';
	import { findIdentity, loadIdentity, type Identity } from './api.ts';
	import IdentityMarks from './IdentityMarks.svelte';

	interface Props {
		username: string;
	}

	let { username }: Props = $props();

	const access = getConsoleAccess();

	let identity = $state.raw<Identity | null>(null);
	let failure = $state.raw<ApiFailure | null>(null);
	let missing = $state(false);

	onMount(() => void load());

	async function load() {
		failure = null;
		const result = await findIdentity(username);
		if (result.ok) {
			identity = result.value;
			missing = result.value === null;
		} else {
			failure = result.failure;
		}
	}

	async function refresh(current: Identity | null) {
		if (current === null) return;
		failure = null;
		const result = await loadIdentity(current.id);
		if (result.ok) {
			identity = result.value;
		} else if (result.failure.kind === 'error' && result.failure.status === NOT_FOUND_STATUS) {
			identity = null;
			missing = true;
		} else {
			failure = result.failure;
		}
	}
</script>

<ConsolePanel title={identity?.username ?? username} description={identity?.displayName}>
	<p class="links">
		<a href={resolve('/console/accounts')}>{m.console_accounts_back()}</a>
		{#if identity}
			<a href={resolve('/@[username]', { username: identity.username })}>
				{m.console_accounts_profile()}
			</a>
		{/if}
	</p>
	{#if failure}
		<LoadFailure
			title={m.console_accounts_load_failed()}
			message={describeSettingsFailure(failure)}
			onretry={() => void load()}
		/>
	{/if}
	{#if identity}
		<IdentityMarks {identity} />
		{#if access.can('accounts.admit')}
			<IdentityAdmission {identity} />
		{/if}
		{#if access.can('accounts.restrict')}
			<IdentityRestrictions {identity} onchange={() => void refresh(identity)} />
		{/if}
		{#if access.can('roles.assign')}
			<IdentityRoles {identity} />
		{/if}
	{:else if missing}
		<p class="note" role="status">{m.console_accounts_missing({ username })}</p>
	{:else if !failure}
		<p class="note" role="status">{m.console_list_loading()}</p>
	{/if}
</ConsolePanel>

<style>
	.links {
		display: flex;
		flex-wrap: wrap;
		gap: var(--space-2) var(--space-5);
		font-size: var(--font-size-sm);
	}

	.note {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}
</style>
