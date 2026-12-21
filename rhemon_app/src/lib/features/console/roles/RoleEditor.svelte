<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { onMount } from 'svelte';
	import { resolve } from '$app/paths';
	import type { ApiFailure } from '#lib/api/client.ts';
	import Button from '#lib/components/ui/Button.svelte';
	import Notice from '#lib/components/ui/Notice.svelte';
	import LoadFailure from '#lib/features/account-settings/LoadFailure.svelte';
	import StatusMessage from '#lib/features/account-settings/StatusMessage.svelte';
	import { getAccountSession } from '#lib/features/auth/account-session.svelte.ts';
	import FormAlert from '#lib/features/auth/FormAlert.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { getConsoleAccess } from '../console-access.svelte.ts';
	import ConsolePanel from '../ConsolePanel.svelte';
	import IdentitySearch from '../identities/IdentitySearch.svelte';
	import PanelSection from '../PanelSection.svelte';
	import {
		grantRolePermission,
		loadPermissionCatalog,
		loadRole,
		revokeRolePermission,
		type CatalogPermission,
		type Role
	} from './api.ts';
	import DeleteRoleDialog from './DeleteRoleDialog.svelte';
	import { describeRoleFailure } from './failures.ts';
	import { describePermission, listPermissionNames } from './permission-texts.ts';
	import { listMissingPermissions } from './role-rules.ts';
	import RoleNameForm from './RoleNameForm.svelte';
	import RolePermissions from './RolePermissions.svelte';

	interface Props {
		roleId: string;
	}

	let { roleId }: Props = $props();

	const session = getAccountSession();
	const access = getConsoleAccess();

	let role = $state.raw<Role | null>(null);
	let catalog = $state.raw<readonly CatalogPermission[]>([]);
	let loadFailure = $state.raw<ApiFailure | null>(null);
	let pendingPermission = $state<string | null>(null);
	let failure = $state<string | null>(null);
	let announcement = $state<string | null>(null);
	let confirmingDeletion = $state(false);
	let deleted = $state(false);

	const editable = $derived(access.can('roles.manage'));
	const missing = $derived(
		role ? listMissingPermissions(role.permissions, access.permissions) : []
	);
	const locked = $derived(missing.length > 0);

	onMount(() => void load());

	async function load() {
		loadFailure = null;
		const [loadedRole, loadedCatalog] = await Promise.all([
			loadRole(roleId),
			loadPermissionCatalog()
		]);
		if (!loadedRole.ok) {
			loadFailure = loadedRole.failure;
		} else if (!loadedCatalog.ok) {
			loadFailure = loadedCatalog.failure;
		} else {
			role = loadedRole.value;
			catalog = loadedCatalog.value;
		}
	}

	async function refresh() {
		const accountId = session.account?.id;
		await Promise.all([load(), accountId ? access.load(accountId) : undefined]);
	}

	async function changePermission(permission: CatalogPermission, granted: boolean) {
		if (pendingPermission !== null) return;
		pendingPermission = permission.key;
		failure = null;
		announcement = null;
		const result = granted
			? await grantRolePermission(roleId, permission.key)
			: await revokeRolePermission(roleId, permission.key);
		if (result.ok) {
			const { label } = describePermission(permission);
			await refresh();
			announcement = granted
				? m.console_roles_granted_status({ permission: label })
				: m.console_roles_revoked_status({ permission: label });
		} else {
			const described = describeRoleFailure(result.failure, 'role');
			failure = described.message;
			if (described.stale) await refresh();
		}
		pendingPermission = null;
	}

	function showRenamed(renamed: Role) {
		role = renamed;
		failure = null;
		announcement = m.console_roles_renamed({ role: renamed.name });
		if (session.account) void access.load(session.account.id);
	}

	function showDeleted() {
		confirmingDeletion = false;
		deleted = true;
		failure = null;
		announcement = role ? m.console_roles_deleted({ role: role.name }) : null;
		if (session.account) void access.load(session.account.id);
	}
</script>

<ConsolePanel title={role?.name ?? m.console_roles_title()}>
	<p class="back"><a href={resolve('/console/roles')}>{m.console_roles_back()}</a></p>
	<StatusMessage message={announcement} />
	{#if deleted}
		<p class="note">{m.console_roles_deleted_text()}</p>
	{:else if loadFailure}
		<LoadFailure
			title={m.console_roles_load_one_failed()}
			message={describeRoleFailure(loadFailure, 'role').message}
			onretry={() => void load()}
		/>
	{:else if role === null}
		<p class="note" role="status">{m.console_list_loading()}</p>
	{/if}
	{#if role && !deleted}
		{#if editable && locked}
			<Notice title={m.console_roles_locked_title()}>
				{m.console_roles_locked_text({ permissions: listPermissionNames(missing) })}
			</Notice>
		{/if}
		{#if failure}
			<FormAlert title={m.console_roles_change_failed()} message={failure} />
		{/if}
		{#if editable}
			<RoleNameForm {role} {locked} onrename={showRenamed} onstale={() => void refresh()} />
		{/if}
		<PanelSection
			title={m.console_roles_permissions()}
			description={editable ? m.console_roles_permissions_effect() : undefined}
		>
			<RolePermissions
				{role}
				{catalog}
				{editable}
				{locked}
				pending={pendingPermission}
				onchange={changePermission}
			/>
		</PanelSection>
		{#if access.can('roles.assign')}
			<PanelSection
				title={m.console_roles_assign_title()}
				description={m.console_roles_assign_text()}
			>
				<IdentitySearch />
			</PanelSection>
		{/if}
		{#if editable}
			<PanelSection
				title={m.console_roles_delete_heading()}
				description={m.console_roles_delete_hint()}
			>
				<div>
					<Button disabled={locked} onclick={() => (confirmingDeletion = true)}>
						{m.console_roles_delete()}
					</Button>
				</div>
			</PanelSection>
		{/if}
	{/if}
</ConsolePanel>

{#if role && confirmingDeletion}
	<DeleteRoleDialog
		{role}
		ondelete={showDeleted}
		onstale={() => void refresh()}
		onclose={() => (confirmingDeletion = false)}
	/>
{/if}

<style>
	.back {
		font-size: var(--font-size-sm);
	}

	.note {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}
</style>
