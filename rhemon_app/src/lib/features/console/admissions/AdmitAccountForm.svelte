<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import Button from '#lib/components/ui/Button.svelte';
	import TextField from '#lib/components/ui/TextField.svelte';
	import { focusFirstInvalidField } from '#lib/features/auth/focus.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { findIdentity, normalizeUsernameQuery } from '../identities/api.ts';
	import { grantAdmission } from './api.ts';
	import { describeAdmissionFailure } from './failures.ts';

	interface Props {
		onadmitted: (username: string) => void;
	}

	let { onadmitted }: Props = $props();

	let username = $state('');
	let error = $state<string>();
	let admitting = $state(false);
	let form = $state<HTMLFormElement>();

	async function admit(event: SubmitEvent) {
		event.preventDefault();
		if (admitting) return;
		const wanted = normalizeUsernameQuery(username);
		error = wanted === '' ? m.console_admissions_admit_missing() : undefined;
		if (error) {
			await focusFirstInvalidField(form);
			return;
		}
		admitting = true;
		const found = await findIdentity(wanted);
		if (!found.ok || found.value === null) {
			admitting = false;
			error = found.ok
				? m.console_accounts_missing({ username: wanted })
				: describeAdmissionFailure(found.failure);
			await focusFirstInvalidField(form);
			return;
		}
		const result = await grantAdmission(found.value.id);
		admitting = false;
		if (!result.ok) {
			error = describeAdmissionFailure(result.failure);
			await focusFirstInvalidField(form);
			return;
		}
		username = '';
		onadmitted(found.value.username);
	}
</script>

<form
	bind:this={form}
	novalidate
	aria-busy={admitting}
	aria-label={m.console_admissions_admit()}
	onsubmit={admit}
>
	<TextField
		label={m.console_admissions_admit_label()}
		hint={m.console_admissions_admit_hint()}
		autocomplete="off"
		spellcheck="false"
		bind:value={username}
		{error}
	/>
	<div>
		<Button type="submit" variant="primary" pending={admitting}>
			{m.console_admissions_admit()}
		</Button>
	</div>
</form>

<style>
	form {
		display: flex;
		flex-wrap: wrap;
		align-items: flex-end;
		gap: var(--space-3);
	}

	form > :global(:first-child) {
		flex: 0 1 var(--size-drawer);
		min-inline-size: 0;
	}
</style>
