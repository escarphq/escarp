<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { onMount } from 'svelte';
	import { resolve } from '$app/paths';
	import type { ApiFailure } from '#lib/api/client.ts';
	import LoadFailure from '#lib/features/account-settings/LoadFailure.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { getConsoleAccess } from '../console-access.svelte.ts';
	import ConsolePanel from '../ConsolePanel.svelte';
	import { loadRoles, type Role } from './api.ts';
	import { describeRoleFailure } from './failures.ts';
	import { listPermissionNames } from './permission-texts.ts';

	const access = getConsoleAccess();

	let roles = $state.raw<readonly Role[] | null>(null);
	let failure = $state.raw<ApiFailure | null>(null);

	onMount(() => void load());

	async function load() {
		failure = null;
		const result = await loadRoles();
		if (result.ok) roles = result.value;
		else failure = result.failure;
	}
</script>

{#snippet createLink()}
	<a class="create" href={resolve('/console/roles/new')}>{m.console_roles_create()}</a>
{/snippet}

<ConsolePanel
	title={m.console_roles_title()}
	description={m.console_roles_explanation()}
	actions={access.can('roles.manage') ? createLink : undefined}
>
	{#if failure}
		<LoadFailure
			title={m.console_roles_load_failed()}
			message={describeRoleFailure(failure, 'role').message}
			onretry={() => void load()}
		/>
	{:else if roles === null}
		<p class="note" role="status">{m.console_list_loading()}</p>
	{:else if roles.length === 0}
		<p class="note">{m.console_roles_none()}</p>
	{:else}
		<ul>
			{#each roles as role (role.id)}
				<li>
					<h3>
						<a href={resolve('/console/roles/[role]', { role: role.id })}>
							<bdi>{role.name}</bdi>
						</a>
					</h3>
					<p>
						{role.permissions.length > 0
							? listPermissionNames(role.permissions)
							: m.console_roles_no_permissions()}
					</p>
				</li>
			{/each}
		</ul>
	{/if}
	{#if access.can('roles.assign')}
		<p class="note">
			{m.console_roles_assign_hint()}
			<a href={resolve('/console/accounts')}>{m.console_accounts_title()}</a>
		</p>
	{/if}
</ConsolePanel>

<style>
	ul {
		display: grid;
		margin: 0;
		padding: 0;
		border-block-start: var(--border-width-thin) solid var(--color-border);
		list-style: none;
	}

	li {
		display: grid;
		gap: var(--space-1);
		min-inline-size: 0;
		padding-block: var(--space-4);
		border-block-end: var(--border-width-thin) solid var(--color-border);
	}

	h3 {
		font-size: var(--font-size-md);
		overflow-wrap: anywhere;
	}

	p {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	.create {
		display: inline-flex;
		align-items: center;
		min-block-size: var(--size-control);
		padding-inline: var(--space-4);
		border-radius: var(--radius-md);
		background-color: var(--color-action);
		color: var(--color-on-action);
		font-weight: var(--font-weight-medium);
		text-decoration: none;
	}

	.create:hover {
		background-color: var(--color-action-hover);
	}

	@media (forced-colors: active) {
		.create {
			border: var(--border-width-thin) solid LinkText;
		}
	}
</style>
