<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { onMount } from 'svelte';
	import { invalidateAll } from '$app/navigation';
	import type { ApiFailure } from '#lib/api/client.ts';
	import Button from '#lib/components/ui/Button.svelte';
	import LoadFailure from '#lib/features/account-settings/LoadFailure.svelte';
	import StatusMessage from '#lib/features/account-settings/StatusMessage.svelte';
	import type { InstanceAccess, RegistrationMode } from '#lib/features/instance-access/instance.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { formatRecordTime } from '../audit/format.ts';
	import ConsolePanel from '../ConsolePanel.svelte';
	import ChoiceOption from '../redactions/ChoiceOption.svelte';
	import {
		ACCESS_MODES,
		loadAccessSettings,
		REGISTRATION_MODES,
		type AccessSettings,
		type AccessSettingsChange
	} from './api.ts';
	import ConfirmAccessChangeDialog from './ConfirmAccessChangeDialog.svelte';
	import { findChange } from './consequences.ts';
	import { describeAccessSettingsFailure } from './failures.ts';
	import { ACCESS_TEXTS, REGISTRATION_TEXTS } from './labels.ts';

	const id = $props.id();

	let settings = $state.raw<AccessSettings | null>(null);
	let loadFailure = $state.raw<ApiFailure | null>(null);
	let access = $state<InstanceAccess>('public');
	let registration = $state<RegistrationMode>('open');
	let confirming = $state.raw<AccessSettingsChange | null>(null);
	let announcement = $state<string | null>(null);

	const change = $derived(settings ? findChange(settings, access, registration) : {});
	const changed = $derived(Object.keys(change).length > 0);

	onMount(() => void load());

	function show(current: AccessSettings) {
		settings = current;
		access = current.access;
		registration = current.registration;
	}

	async function load() {
		loadFailure = null;
		const result = await loadAccessSettings();
		if (result.ok) show(result.value);
		else loadFailure = result.failure;
	}

	function review(event: SubmitEvent) {
		event.preventDefault();
		announcement = null;
		if (changed) confirming = change;
	}

	function discardChanges() {
		if (settings) show(settings);
	}

	async function closeConfirmation() {
		confirming = null;
		const result = await loadAccessSettings();
		if (result.ok) settings = result.value;
	}

	function finish(current: AccessSettings) {
		confirming = null;
		show(current);
		announcement = m.console_access_saved();
		void invalidateAll();
	}
</script>

<ConsolePanel title={m.console_access_title()} description={m.console_access_description()}>
	<StatusMessage message={announcement} />
	{#if loadFailure}
		<LoadFailure
			title={m.console_access_load_failed()}
			message={describeAccessSettingsFailure(loadFailure)}
			onretry={() => void load()}
		/>
	{:else if settings === null}
		<p class="note" role="status">{m.console_list_loading()}</p>
	{:else}
		<dl class="current">
			<div>
				<dt>{m.console_access_current_access()}</dt>
				<dd>{ACCESS_TEXTS[settings.access].label()}</dd>
			</div>
			<div>
				<dt>{m.console_access_current_registration()}</dt>
				<dd>{REGISTRATION_TEXTS[settings.registration].label()}</dd>
			</div>
			<div>
				<dt>{m.console_access_current_changed()}</dt>
				<dd>
					{formatRecordTime(settings.updatedAt)}
					{#if settings.updatedBy}
						· {settings.updatedBy.username}
					{/if}
				</dd>
			</div>
		</dl>
		<form novalidate aria-label={m.console_access_title()} onsubmit={review}>
			<fieldset>
				<legend>{m.console_access_legend()}</legend>
				{#each ACCESS_MODES as mode (mode)}
					<ChoiceOption
						type="radio"
						name="{id}-access"
						checked={access === mode}
						hint={ACCESS_TEXTS[mode].hint()}
						onchange={() => (access = mode)}
					>
						{ACCESS_TEXTS[mode].label()}
					</ChoiceOption>
				{/each}
			</fieldset>
			<fieldset>
				<legend>{m.console_access_registration_legend()}</legend>
				{#each REGISTRATION_MODES as mode (mode)}
					<ChoiceOption
						type="radio"
						name="{id}-registration"
						checked={registration === mode}
						hint={REGISTRATION_TEXTS[mode].hint()}
						onchange={() => (registration = mode)}
					>
						{REGISTRATION_TEXTS[mode].label()}
					</ChoiceOption>
				{/each}
			</fieldset>
			<div class="actions">
				<Button type="submit" variant="primary" disabled={!changed}>
					{m.console_access_review()}
				</Button>
				{#if changed}
					<Button onclick={discardChanges}>{m.console_access_reset()}</Button>
				{/if}
			</div>
		</form>
	{/if}
</ConsolePanel>

{#if confirming}
	<ConfirmAccessChangeDialog
		change={confirming}
		{registration}
		onchanged={finish}
		onclose={closeConfirmation}
	/>
{/if}

<style>
	.current {
		display: flex;
		flex-wrap: wrap;
		gap: var(--space-2) var(--space-6);
		margin: 0;
	}

	.current > div {
		display: grid;
		gap: var(--space-1);
	}

	dt {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	dd {
		margin: 0;
		font-weight: var(--font-weight-medium);
	}

	form {
		display: grid;
		gap: var(--space-5);
		max-inline-size: var(--measure-reading);
	}

	fieldset {
		display: grid;
		gap: var(--space-2);
		margin: 0;
		padding: 0;
		border: 0;
	}

	legend {
		margin-block-end: var(--space-2);
		font-weight: var(--font-weight-semibold);
	}

	.actions {
		display: flex;
		flex-wrap: wrap;
		gap: var(--space-2);
	}

	.note {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}
</style>
