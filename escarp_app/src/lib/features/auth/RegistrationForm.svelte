<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import Button from '#lib/components/ui/Button.svelte';
	import TextField from '#lib/components/ui/TextField.svelte';
	import { registerAccount, type VerificationEmailRequest } from './api.ts';
	import { describeGeneralFailure } from './failures.ts';
	import { focusFirstInvalidField } from './focus.ts';
	import FormAlert from './FormAlert.svelte';
	import PasswordField from './PasswordField.svelte';
	import {
		normalizeDisplayName,
		PASSWORD_MAX_LENGTH,
		PASSWORD_MIN_LENGTH,
		PASSWORD_RULES,
		USERNAME_MAX_LENGTH,
		USERNAME_MIN_LENGTH,
		USERNAME_RULES,
		validateDisplayName,
		validateEmailAddress,
		validateNewPassword,
		validateUsername
	} from './validation.ts';

	type Field = 'username' | 'displayName' | 'email' | 'password';
	type FieldErrors = Partial<Record<Field, string>>;

	interface Props {
		onregistered: (registration: VerificationEmailRequest) => void;
	}

	const SERVER_FIELD_ERRORS: Record<string, { field: Field; message: string }> = {
		invalid_username: {
			field: 'username',
			message: `Use ${USERNAME_MIN_LENGTH}–${USERNAME_MAX_LENGTH} letters, digits, underscores and periods.`
		},
		username_reserved: {
			field: 'username',
			message: 'This username is reserved. Choose a different one.'
		},
		username_taken: {
			field: 'username',
			message: 'This username is already taken. Choose a different one.'
		},
		invalid_display_name: {
			field: 'displayName',
			message: 'Remove line breaks, control characters and invisible formatting characters.'
		},
		invalid_email: {
			field: 'email',
			message: 'Enter a valid email address, such as name@example.com.'
		},
		invalid_password: {
			field: 'password',
			message: `Use between ${PASSWORD_MIN_LENGTH} and ${PASSWORD_MAX_LENGTH} characters.`
		}
	};

	let { onregistered }: Props = $props();

	let form = $state<HTMLFormElement>();
	let username = $state('');
	let displayName = $state('');
	let email = $state('');
	let password = $state('');
	let passwordVisible = $state(false);
	let attempted = $state(false);
	let submitting = $state(false);
	let serverErrors = $state<FieldErrors>({});
	let formError = $state<string | null>(null);

	const clientErrors = $derived.by((): FieldErrors => {
		if (!attempted) return {};
		return withoutEmpty({
			username: validateUsername(username),
			displayName: validateDisplayName(displayName),
			email: validateEmailAddress(email),
			password: validateNewPassword(password)
		});
	});

	function withoutEmpty(errors: Record<Field, string | null>): FieldErrors {
		return Object.fromEntries(Object.entries(errors).filter(([, message]) => message !== null));
	}

	function errorFor(field: Field): string | undefined {
		return clientErrors[field] ?? serverErrors[field];
	}

	function clearServerError(field: Field) {
		if (serverErrors[field]) serverErrors = { ...serverErrors, [field]: undefined };
	}

	async function submit(event: SubmitEvent) {
		event.preventDefault();
		if (submitting) return;

		attempted = true;
		formError = null;
		if (Object.keys(clientErrors).length > 0) {
			await focusFirstInvalidField(form);
			return;
		}

		submitting = true;
		passwordVisible = false;
		const result = await registerAccount({
			username,
			displayName: normalizeDisplayName(displayName),
			email: email.trim(),
			password
		});
		submitting = false;

		if (result.ok) {
			onregistered({ username: username.toLowerCase(), email: email.trim() });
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
	{#if formError}
		<FormAlert title="Your account was not created" message={formError} />
	{/if}

	<TextField
		label="Username"
		name="username"
		bind:value={username}
		hint={`${USERNAME_RULES} Shown publicly with your contributions.`}
		error={errorFor('username')}
		autocomplete="username"
		autocapitalize="none"
		spellcheck="false"
		required
		oninput={() => clearServerError('username')}
	/>
	<TextField
		label="Display name (optional)"
		name="display_name"
		bind:value={displayName}
		hint="How your name appears to other readers. Any language and script."
		error={errorFor('displayName')}
		autocomplete="nickname"
		oninput={() => clearServerError('displayName')}
	/>
	<TextField
		label="Email address"
		name="email"
		type="email"
		bind:value={email}
		hint="Used to confirm your account. Never shown publicly."
		error={errorFor('email')}
		autocomplete="email"
		spellcheck="false"
		required
		oninput={() => clearServerError('email')}
	/>
	<PasswordField
		label="Password"
		name="password"
		bind:value={password}
		bind:visible={passwordVisible}
		hint={PASSWORD_RULES}
		error={errorFor('password')}
		autocomplete="new-password"
		required
		oninput={() => clearServerError('password')}
	/>

	<div class="actions">
		<Button type="submit" variant="primary" pending={submitting}>
			{submitting ? 'Creating account…' : 'Create account'}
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
