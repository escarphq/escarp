<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import Button from '#lib/components/ui/Button.svelte';
	import Notice from '#lib/components/ui/Notice.svelte';
	import TextField from '#lib/components/ui/TextField.svelte';
	import { requestVerificationEmail } from './api.ts';
	import { describeGeneralFailure } from './failures.ts';
	import { focusElement, focusFirstInvalidField } from './focus.ts';
	import FormAlert from './FormAlert.svelte';
	import { validateEmailAddress, validateUsername } from './validation.ts';

	type Field = 'username' | 'email';

	const SERVER_FIELD_ERRORS: Record<string, { field: Field; message: string }> = {
		invalid_username: { field: 'username', message: 'Enter the username you registered with.' },
		invalid_email: {
			field: 'email',
			message: 'Enter a valid email address, such as name@example.com.'
		}
	};

	let form = $state<HTMLFormElement>();
	let username = $state('');
	let email = $state('');
	let attempted = $state(false);
	let submitting = $state(false);
	let serverErrors = $state<Partial<Record<Field, string>>>({});
	let formError = $state<string | null>(null);
	let acceptedEmail = $state<string | null>(null);
	let confirmation = $state<HTMLElement>();

	const usernameError = $derived(attempted ? validateUsername(username) : null);
	const emailError = $derived(attempted ? validateEmailAddress(email) : null);

	function clearServerError(field: Field) {
		if (serverErrors[field]) serverErrors = { ...serverErrors, [field]: undefined };
	}

	async function submit(event: SubmitEvent) {
		event.preventDefault();
		if (submitting) return;

		attempted = true;
		formError = null;
		acceptedEmail = null;
		if (usernameError || emailError) {
			await focusFirstInvalidField(form);
			return;
		}

		submitting = true;
		const trimmedEmail = email.trim();
		const result = await requestVerificationEmail({ username, email: trimmedEmail });
		submitting = false;

		if (result.ok) {
			acceptedEmail = trimmedEmail;
			await focusElement(() => confirmation);
			return;
		}

		const { failure } = result;
		const fieldError = failure.kind === 'error' ? SERVER_FIELD_ERRORS[failure.code] : undefined;
		if (fieldError) {
			serverErrors = { [fieldError.field]: fieldError.message };
			await focusFirstInvalidField(form);
			return;
		}
		formError = describeGeneralFailure(failure);
	}
</script>

<form method="post" novalidate aria-busy={submitting} bind:this={form} onsubmit={submit}>
	{#if acceptedEmail}
		<div class="confirmation" role="status" tabindex="-1" bind:this={confirmation}>
			<Notice tone="success" title="Request received">
				If an account with this username is waiting for confirmation of {acceptedEmail}, a new link
				is on its way. It can take a few minutes to arrive. Links you received earlier stay valid.
			</Notice>
		</div>
	{/if}
	{#if formError}
		<FormAlert title="No email was requested" message={formError} />
	{/if}

	<TextField
		label="Username"
		name="username"
		bind:value={username}
		error={usernameError ?? serverErrors.username}
		autocomplete="username"
		autocapitalize="none"
		spellcheck="false"
		required
		oninput={() => clearServerError('username')}
	/>
	<TextField
		label="Email address"
		name="email"
		type="email"
		bind:value={email}
		hint="The address you used when you created the account."
		error={emailError ?? serverErrors.email}
		autocomplete="email"
		spellcheck="false"
		required
		oninput={() => clearServerError('email')}
	/>

	<div class="actions">
		<Button type="submit" variant="primary" pending={submitting}>
			{submitting ? 'Sending…' : 'Send confirmation email'}
		</Button>
	</div>
</form>

<style>
	form {
		display: grid;
		gap: var(--space-5);
	}

	.confirmation:focus {
		outline: none;
	}

	.actions {
		display: flex;
		padding-block-start: var(--space-2);
	}
</style>
