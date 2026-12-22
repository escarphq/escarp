<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import Button from '#lib/components/ui/Button.svelte';
	import Dialog from '#lib/components/ui/Dialog.svelte';
	import FormAlert from '#lib/features/auth/FormAlert.svelte';
	import type { RegistrationMode } from '#lib/features/instance-access/instance.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { changeAccessSettings, type AccessSettings, type AccessSettingsChange } from './api.ts';
	import { listConsequences } from './consequences.ts';
	import { describeAccessSettingsFailure } from './failures.ts';

	interface Props {
		change: AccessSettingsChange;
		registration: RegistrationMode;
		onchanged: (settings: AccessSettings) => void;
		onclose: () => void;
	}

	let { change, registration, onchanged, onclose }: Props = $props();

	let failure = $state<string | null>(null);
	let saving = $state(false);

	const title = $derived(
		change.access === 'private'
			? m.console_access_confirm_private()
			: change.access === 'public'
				? m.console_access_confirm_public()
				: m.console_access_confirm_registration()
	);
	const consequences = $derived(listConsequences(change, registration));

	async function save() {
		if (saving) return;
		failure = null;
		saving = true;
		const result = await changeAccessSettings(change);
		saving = false;
		if (result.ok) onchanged(result.value);
		else failure = describeAccessSettingsFailure(result.failure);
	}
</script>

<Dialog {title} description={m.console_access_confirm_text()} busy={saving} {onclose}>
	{#snippet children(close)}
		<div class="content">
			<ul>
				{#each consequences as consequence (consequence)}
					<li>{consequence}</li>
				{/each}
			</ul>
			{#if failure}
				<FormAlert title={m.console_access_save_failed()} message={failure} />
			{/if}
			<div class="actions">
				<Button disabled={saving} onclick={close}>{m.console_cancel()}</Button>
				<Button variant="primary" pending={saving} onclick={() => void save()}>{title}</Button>
			</div>
		</div>
	{/snippet}
</Dialog>

<style>
	.content {
		display: grid;
		gap: var(--space-4);
	}

	ul {
		display: grid;
		gap: var(--space-2);
		margin: 0;
		padding-inline-start: var(--space-5);
	}

	.actions {
		display: flex;
		flex-wrap: wrap;
		justify-content: flex-end;
		gap: var(--space-2);
	}
</style>
