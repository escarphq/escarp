<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import Button from '#lib/components/ui/Button.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { confirmPasswordReset } from './api.ts';
	import { describeGeneralFailure } from './failures.ts';
	import { focusFirstInvalidField } from './focus.ts';
	import FormAlert from './FormAlert.svelte';
	import PasswordField from './PasswordField.svelte';
	import {
		describePasswordLengthLimits,
		describePasswordRules,
		validateNewPassword
	} from './validation.ts';

	interface Props {
		token: string;
		submitting: boolean;
		onreset: () => void;
		onrejected: () => void;
	}

	let { token, submitting = $bindable(), onreset, onrejected }: Props = $props();

	let form = $state<HTMLFormElement>();
	let password = $state('');
	let confirmation = $state('');
	let passwordsVisible = $state(false);
	let attempted = $state(false);
	let serverError = $state<string | null>(null);
	let formError = $state<string | null>(null);

	const passwordError = $derived(
		(attempted ? validateNewPassword(password) : null) ?? serverError ?? undefined
	);
	const confirmationError = $derived(
		attempted && confirmation !== password ? m.auth_password_mismatch() : undefined
	);

	async function submit(event: SubmitEvent) {
		event.preventDefault();
		if (submitting) return;

		attempted = true;
		serverError = null;
		formError = null;
		if (passwordError || confirmationError) {
			await focusFirstInvalidField(form);
			return;
		}

		submitting = true;
		passwordsVisible = false;
		const result = await confirmPasswordReset({ token, newPassword: password });
		submitting = false;

		if (result.ok) {
			onreset();
			return;
		}
		if (result.failure.kind === 'error' && result.failure.code === 'invalid_token') {
			onrejected();
			return;
		}
		if (result.failure.kind === 'error' && result.failure.code === 'invalid_password') {
			serverError = describePasswordLengthLimits();
			await focusFirstInvalidField(form);
			return;
		}
		formError = describeGeneralFailure(result.failure);
	}
</script>

<form method="post" novalidate aria-busy={submitting} bind:this={form} onsubmit={submit}>
	{#if formError}
		<FormAlert title={m.auth_reset_failed_title()} message={formError} />
	{/if}

	<PasswordField
		label={m.auth_password_new()}
		name="new_password"
		bind:value={password}
		bind:visible={passwordsVisible}
		hint={describePasswordRules()}
		error={passwordError}
		autocomplete="new-password"
		required
		oninput={() => (serverError = null)}
	/>
	<PasswordField
		label={m.auth_password_confirm()}
		name="new_password_confirmation"
		bind:value={confirmation}
		bind:visible={passwordsVisible}
		error={confirmationError}
		autocomplete="new-password"
		required
	/>

	<div class="actions">
		<Button type="submit" variant="primary" pending={submitting}>
			{submitting ? m.auth_reset_pending() : m.auth_reset_title()}
		</Button>
	</div>
</form>

<style>
	form {
		display: grid;
		gap: var(--space-5);
	}

	.actions {
		display: flex;
		padding-block-start: var(--space-2);
	}
</style>
