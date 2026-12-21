<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { onMount } from 'svelte';
	import { SvelteSet } from 'svelte/reactivity';
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import type { ApiFailure } from '#lib/api/client.ts';
	import Button from '#lib/components/ui/Button.svelte';
	import TextField from '#lib/components/ui/TextField.svelte';
	import LoadFailure from '#lib/features/account-settings/LoadFailure.svelte';
	import { describeSettingsFailure } from '#lib/features/account-settings/failures.ts';
	import { focusFirstInvalidField } from '#lib/features/auth/focus.ts';
	import FormAlert from '#lib/features/auth/FormAlert.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { getConsoleAccess } from '../console-access.svelte.ts';
	import ConsolePanel from '../ConsolePanel.svelte';
	import {
		createRole,
		loadPermissionCatalog,
		MAX_ROLE_NAME_LENGTH,
		type CatalogPermission
	} from './api.ts';
	import { describeRoleFailure } from './failures.ts';
	import PermissionText from './PermissionText.svelte';

	const access = getConsoleAccess();
	const chosen = new SvelteSet<string>();

	let form = $state<HTMLFormElement>();
	let catalog = $state.raw<readonly CatalogPermission[] | null>(null);
	let loadFailure = $state.raw<ApiFailure | null>(null);
	let name = $state('');
	let nameError = $state<string>();
	let failure = $state<string | null>(null);
	let creating = $state(false);

	onMount(() => void load());

	async function load() {
		loadFailure = null;
		const result = await loadPermissionCatalog();
		if (result.ok) catalog = result.value;
		else loadFailure = result.failure;
	}

	function choose(key: string, checked: boolean) {
		if (checked) chosen.add(key);
		else chosen.delete(key);
	}

	async function create(event: SubmitEvent) {
		event.preventDefault();
		if (creating) return;
		failure = null;
		const newName = name.trim();
		nameError = newName === '' ? m.console_roles_name_missing() : undefined;
		if (nameError) {
			await focusFirstInvalidField(form);
			return;
		}
		creating = true;
		const result = await createRole(newName, [...chosen]);
		creating = false;
		if (result.ok) {
			await goto(resolve('/console/roles/[role]', { role: result.value.id }));
			return;
		}
		const described = describeRoleFailure(result.failure, 'create');
		if (described.field === 'name') {
			nameError = described.message;
			await focusFirstInvalidField(form);
		} else {
			failure = described.message;
		}
	}
</script>

<ConsolePanel title={m.console_roles_create()}>
	<p class="back"><a href={resolve('/console/roles')}>{m.console_roles_back()}</a></p>
	{#if !access.can('roles.manage')}
		<p class="note">{m.console_denied_text()}</p>
	{:else if loadFailure}
		<LoadFailure
			title={m.console_roles_catalog_failed()}
			message={describeSettingsFailure(loadFailure)}
			onretry={() => void load()}
		/>
	{:else if catalog === null}
		<p class="note" role="status">{m.console_list_loading()}</p>
	{:else}
		<form bind:this={form} novalidate aria-busy={creating} onsubmit={create}>
			<TextField
				label={m.console_roles_name()}
				bind:value={name}
				maxlength={MAX_ROLE_NAME_LENGTH}
				hint={m.console_roles_name_hint()}
				error={nameError}
				autocomplete="off"
			/>
			<fieldset>
				<legend>{m.console_roles_permissions()}</legend>
				<p class="note">{m.console_roles_permissions_hint()}</p>
				<ul>
					{#each catalog as permission (permission.key)}
						{@const own = access.can(permission.key)}
						<li>
							<label class={{ unavailable: !own }}>
								<input
									type="checkbox"
									checked={chosen.has(permission.key)}
									disabled={!own}
									onchange={(event) => choose(permission.key, event.currentTarget.checked)}
								/>
								<PermissionText {permission} note={own ? undefined : m.console_roles_not_held()} />
							</label>
						</li>
					{/each}
				</ul>
			</fieldset>
			{#if failure}
				<FormAlert title={m.console_roles_create_failed()} message={failure} />
			{/if}
			<div>
				<Button type="submit" variant="primary" pending={creating}>
					{creating ? m.common_saving() : m.console_roles_create_submit()}
				</Button>
			</div>
		</form>
	{/if}
</ConsolePanel>

<style>
	.back {
		font-size: var(--font-size-sm);
	}

	.note {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	form {
		display: grid;
		gap: var(--space-5);
		max-inline-size: var(--size-settings-content);
	}

	fieldset {
		display: grid;
		gap: var(--space-2);
		min-inline-size: 0;
		padding: 0;
		border: 0;
	}

	legend {
		padding: 0;
		font-weight: var(--font-weight-semibold);
	}

	ul {
		margin: 0;
		padding: 0;
		border-block-start: var(--border-width-thin) solid var(--color-border);
		list-style: none;
	}

	li {
		border-block-end: var(--border-width-thin) solid var(--color-border);
	}

	label {
		display: grid;
		grid-template-columns: auto minmax(0, 1fr);
		gap: var(--space-3);
		padding-block: var(--space-3);
		cursor: pointer;
	}

	label.unavailable {
		cursor: not-allowed;
	}

	input {
		inline-size: var(--size-icon);
		block-size: var(--size-icon);
		margin-block-start: calc((1lh - var(--size-icon)) / 2);
		accent-color: var(--color-action);
	}
</style>
