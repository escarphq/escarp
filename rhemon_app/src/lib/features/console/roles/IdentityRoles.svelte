<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { onMount, tick } from 'svelte';
	import { resolve } from '$app/paths';
	import type { ApiFailure, ApiResult } from '#lib/api/client.ts';
	import Button from '#lib/components/ui/Button.svelte';
	import SelectField from '#lib/components/ui/SelectField.svelte';
	import LoadFailure from '#lib/features/account-settings/LoadFailure.svelte';
	import StatusMessage from '#lib/features/account-settings/StatusMessage.svelte';
	import { getAccountSession } from '#lib/features/auth/account-session.svelte.ts';
	import FormAlert from '#lib/features/auth/FormAlert.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { getConsoleAccess } from '../console-access.svelte.ts';
	import type { Identity } from '../identities/api.ts';
	import PanelSection from '../PanelSection.svelte';
	import type { RoleReference } from '../permissions.ts';
	import { assignRole, loadIdentityRoles, loadRoles, unassignRole, type Role } from './api.ts';
	import { describeRoleFailure } from './failures.ts';
	import { listPermissionNames } from './permission-texts.ts';
	import { listMissingPermissions, listOfferedRoles } from './role-rules.ts';

	interface Props {
		identity: Identity;
	}

	let { identity }: Props = $props();

	const NO_ROLE = '';

	const session = getAccountSession();
	const access = getConsoleAccess();

	let heading = $state<HTMLHeadingElement>();
	let roles = $state.raw<readonly Role[]>([]);
	let held = $state.raw<readonly RoleReference[] | null>(null);
	let loadFailure = $state.raw<ApiFailure | null>(null);
	let selected = $state(NO_ROLE);
	let pendingRole = $state<string | null>(null);
	let failure = $state<string | null>(null);
	let announcement = $state<string | null>(null);

	const heldIds = $derived(new Set(held?.map((role) => role.id)));
	const offered = $derived(listOfferedRoles(roles, heldIds, access.permissions));
	const isOwnAccount = $derived(session.account?.id === identity.id);

	onMount(() => void load());

	async function load() {
		loadFailure = null;
		const [loadedRoles, loadedHeld] = await Promise.all([
			loadRoles(),
			loadIdentityRoles(identity.id)
		]);
		if (!loadedRoles.ok) {
			loadFailure = loadedRoles.failure;
		} else if (!loadedHeld.ok) {
			loadFailure = loadedHeld.failure;
		} else {
			roles = loadedRoles.value;
			held = loadedHeld.value;
		}
	}

	async function change(
		role: RoleReference,
		send: (identityId: string, roleId: string) => Promise<ApiResult>,
		message: string
	): Promise<boolean> {
		if (pendingRole !== null) return false;
		pendingRole = role.id;
		failure = null;
		announcement = null;
		const result = await send(identity.id, role.id);
		const described = result.ok ? null : describeRoleFailure(result.failure, 'account');
		failure = described?.message ?? null;
		if (described === null || described.stale) {
			await Promise.all([load(), session.account ? access.load(session.account.id) : undefined]);
		}
		if (result.ok) announcement = message;
		pendingRole = null;
		return result.ok;
	}

	async function assign(event: SubmitEvent) {
		event.preventDefault();
		const role = offered.assignable.find(({ id }) => id === selected);
		if (!role) return;
		const message = m.console_roles_assigned({ role: role.name, username: identity.username });
		if (await change(role, assignRole, message)) selected = NO_ROLE;
	}

	async function unassign(role: RoleReference) {
		const message = m.console_roles_unassigned({ role: role.name, username: identity.username });
		if (await change(role, unassignRole, message)) {
			await tick();
			heading?.focus();
		}
	}
</script>

<PanelSection
	title={m.console_roles_title()}
	description={m.console_roles_account_explanation()}
	bind:heading
>
	<StatusMessage message={announcement} />
	{#if failure}
		<FormAlert title={m.console_roles_change_failed()} message={failure} />
	{/if}
	{#if loadFailure}
		<LoadFailure
			title={m.console_roles_load_failed()}
			message={describeRoleFailure(loadFailure, 'account').message}
			onretry={() => void load()}
		/>
	{:else if held === null}
		<p class="note" role="status">{m.console_list_loading()}</p>
	{/if}
	{#if held !== null}
		{#if isOwnAccount && held.length > 0}
			<p class="note">{m.console_roles_own_account()}</p>
		{/if}
		{#if held.length === 0}
			<p class="note">{m.console_roles_account_none()}</p>
		{:else}
			<ul aria-label={m.console_roles_title()}>
				{#each held as reference (reference.id)}
					{@const permissions = roles.find(({ id }) => id === reference.id)?.permissions ?? []}
					{@const missing = listMissingPermissions(permissions, access.permissions)}
					<li>
						<div class="role">
							<a href={resolve('/console/roles/[role]', { role: reference.id })}>
								<bdi>{reference.name}</bdi>
							</a>
							{#if permissions.length > 0}
								<p class="note">{listPermissionNames(permissions)}</p>
							{/if}
							{#if missing.length > 0}
								<p class="note reason">
									{m.console_roles_locked_text({ permissions: listPermissionNames(missing) })}
								</p>
							{/if}
						</div>
						<Button
							disabled={missing.length > 0}
							pending={pendingRole === reference.id}
							aria-label={m.console_roles_unassign_label({ role: reference.name })}
							onclick={() => void unassign(reference)}
						>
							{m.console_roles_revoke()}
						</Button>
					</li>
				{/each}
			</ul>
		{/if}
		{#if !identity.verified}
			<p class="note">{m.console_roles_unverified()}</p>
		{/if}
		{#if offered.assignable.length > 0}
			<form onsubmit={assign}>
				<div class="choice">
					<SelectField
						label={m.console_roles_assign_label()}
						options={[
							{ value: NO_ROLE, label: m.console_roles_assign_placeholder() },
							...offered.assignable.map(({ id, name }) => ({ value: id, label: name }))
						]}
						bind:value={selected}
					/>
				</div>
				<Button
					type="submit"
					disabled={selected === NO_ROLE}
					pending={pendingRole !== null && pendingRole === selected}
				>
					{m.console_roles_assign()}
				</Button>
			</form>
		{/if}
		{#if offered.exceeding.length > 0}
			<p class="note">{m.console_roles_exceeding({ count: offered.exceeding.length })}</p>
		{/if}
	{/if}
</PanelSection>

<style>
	.note {
		max-inline-size: var(--measure-reading);
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	.reason {
		font-style: italic;
	}

	ul {
		margin: 0;
		padding: 0;
		border-block-start: var(--border-width-thin) solid var(--color-border);
		list-style: none;
	}

	li {
		display: grid;
		grid-template-columns: minmax(0, 1fr) auto;
		gap: var(--space-2) var(--space-4);
		align-items: center;
		padding-block: var(--space-3);
	}

	li + li {
		border-block-start: var(--border-width-thin) solid var(--color-border);
	}

	.role {
		display: grid;
		gap: var(--space-1);
		overflow-wrap: anywhere;
	}

	a {
		justify-self: start;
		font-weight: var(--font-weight-medium);
	}

	form {
		display: flex;
		flex-wrap: wrap;
		align-items: flex-end;
		gap: var(--space-3);
		max-inline-size: var(--size-settings-content);
	}

	.choice {
		flex: 1 1 var(--size-settings-label);
		min-inline-size: 0;
	}
</style>
