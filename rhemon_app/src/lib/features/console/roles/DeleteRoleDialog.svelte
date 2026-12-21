<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import Button from '#lib/components/ui/Button.svelte';
	import Dialog from '#lib/components/ui/Dialog.svelte';
	import FormAlert from '#lib/features/auth/FormAlert.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { deleteRole, type Role } from './api.ts';
	import { describeRoleFailure } from './failures.ts';
	import { listPermissionNames } from './permission-texts.ts';

	interface Props {
		role: Role;
		ondelete: () => void;
		onstale: () => void;
		onclose: () => void;
	}

	let { role, ondelete, onstale, onclose }: Props = $props();

	let failure = $state<string | null>(null);
	let deleting = $state(false);

	async function confirm() {
		if (deleting) return;
		failure = null;
		deleting = true;
		const result = await deleteRole(role.id);
		deleting = false;
		if (result.ok) {
			ondelete();
			return;
		}
		const described = describeRoleFailure(result.failure, 'role');
		failure = described.message;
		if (described.stale) onstale();
	}
</script>

<Dialog
	title={m.console_roles_delete_title({ role: role.name })}
	description={role.permissions.length > 0
		? m.console_roles_delete_text({ permissions: listPermissionNames(role.permissions) })
		: m.console_roles_delete_text_empty()}
	busy={deleting}
	{onclose}
>
	{#snippet children(close)}
		{#if failure}
			<FormAlert title={m.console_roles_delete_failed()} message={failure} />
		{/if}
		<div class="actions">
			<Button disabled={deleting} onclick={close}>{m.console_cancel()}</Button>
			<Button variant="primary" pending={deleting} onclick={() => void confirm()}>
				{m.console_roles_delete()}
			</Button>
		</div>
	{/snippet}
</Dialog>

<style>
	.actions {
		display: flex;
		flex-wrap: wrap;
		justify-content: flex-end;
		gap: var(--space-2);
	}
</style>
