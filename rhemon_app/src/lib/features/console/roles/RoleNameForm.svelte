<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { untrack } from 'svelte';
	import Button from '#lib/components/ui/Button.svelte';
	import TextField from '#lib/components/ui/TextField.svelte';
	import { focusFirstInvalidField } from '#lib/features/auth/focus.ts';
	import FormAlert from '#lib/features/auth/FormAlert.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { MAX_ROLE_NAME_LENGTH, renameRole, type Role } from './api.ts';
	import { describeRoleFailure } from './failures.ts';

	interface Props {
		role: Role;
		locked: boolean;
		onrename: (role: Role) => void;
		onstale: () => void;
	}

	let { role, locked, onrename, onstale }: Props = $props();

	let form = $state<HTMLFormElement>();
	let name = $state(untrack(() => role.name));
	let nameError = $state<string>();
	let failure = $state<string | null>(null);
	let saving = $state(false);

	async function rename(event: SubmitEvent) {
		event.preventDefault();
		if (saving) return;
		failure = null;
		const newName = name.trim();
		nameError = newName === '' ? m.console_roles_name_missing() : undefined;
		if (nameError) {
			await focusFirstInvalidField(form);
			return;
		}
		saving = true;
		const result = await renameRole(role.id, newName);
		saving = false;
		if (result.ok) {
			name = result.value.name;
			onrename(result.value);
			return;
		}
		const described = describeRoleFailure(result.failure, 'role');
		if (described.field === 'name') {
			nameError = described.message;
			await focusFirstInvalidField(form);
			return;
		}
		failure = described.message;
		if (described.stale) onstale();
	}
</script>

<form bind:this={form} novalidate aria-busy={saving} onsubmit={rename}>
	<div class="name">
		<TextField
			label={m.console_roles_name()}
			bind:value={name}
			maxlength={MAX_ROLE_NAME_LENGTH}
			error={nameError}
			disabled={locked}
			autocomplete="off"
		/>
	</div>
	<Button type="submit" pending={saving} disabled={locked}>{m.console_roles_rename()}</Button>
</form>
{#if failure}
	<FormAlert title={m.console_roles_change_failed()} message={failure} />
{/if}

<style>
	form {
		display: flex;
		flex-wrap: wrap;
		align-items: flex-start;
		gap: var(--space-3);
		max-inline-size: var(--size-settings-content);
	}

	.name {
		flex: 1 1 var(--size-settings-label);
		min-inline-size: 0;
	}

	@media (width >= 30rem) {
		form > :global(button) {
			margin-block-start: calc(1lh + var(--space-1));
		}
	}
</style>
