<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import Button from '#lib/components/ui/Button.svelte';
	import TextField from '#lib/components/ui/TextField.svelte';
	import { describeInvitationFailure } from '#lib/features/instance-access/invitation-failures.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { registerAccount, type VerificationEmailRequest } from './api.ts';
	import { describeGeneralFailure } from './failures.ts';
	import { focusFirstInvalidField } from './focus.ts';
	import FormAlert from './FormAlert.svelte';
	import PasswordField from './PasswordField.svelte';
	import {
		describePasswordLengthLimits,
		describePasswordRules,
		normalizeDisplayName,
		USERNAME_MAX_LENGTH,
		USERNAME_MIN_LENGTH,
		validateDisplayName,
		validateEmailAddress,
		validateNewPassword,
		validateUsername
	} from './validation.ts';

	type Field = 'username' | 'displayName' | 'email' | 'password';
	type FieldErrors = Partial<Record<Field, string>>;

	interface Props {
		invitationCode?: string;
		onregistered: (registration: VerificationEmailRequest) => void;
		oninvitationrejected?: (message: string) => void;
	}

	const USERNAME_LENGTH = { min: USERNAME_MIN_LENGTH, max: USERNAME_MAX_LENGTH };

	const SERVER_FIELD_ERRORS: Record<string, { field: Field; message: () => string }> = {
		invalid_username: {
			field: 'username',
			message: () => m.auth_username_invalid(USERNAME_LENGTH)
		},
		username_reserved: {
			field: 'username',
			message: m.auth_username_reserved
		},
		username_taken: {
			field: 'username',
			message: m.auth_username_taken
		},
		invalid_display_name: {
			field: 'displayName',
			message: m.auth_display_name_invalid
		},
		invalid_email: {
			field: 'email',
			message: m.auth_email_invalid
		},
		invitation_email_mismatch: {
			field: 'email',
			message: m.invitation_email_mismatch
		},
		invalid_password: {
			field: 'password',
			message: describePasswordLengthLimits
		}
	};

	let { invitationCode, onregistered, oninvitationrejected }: Props = $props();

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
			password,
			invitationCode
		});
		submitting = false;

		if (result.ok) {
			onregistered({ username: username.toLowerCase(), email: email.trim() });
			return;
		}

		const { failure } = result;
		const invitationProblem = describeInvitationFailure(failure);
		if (invitationProblem && oninvitationrejected) {
			oninvitationrejected(invitationProblem);
			return;
		}
		const fieldError = failure.kind === 'error' ? SERVER_FIELD_ERRORS[failure.code] : undefined;
		if (fieldError) {
			serverErrors = { [fieldError.field]: fieldError.message() };
			await focusFirstInvalidField(form);
			return;
		}
		formError = invitationProblem ?? describeGeneralFailure(failure);
	}
</script>

<form method="post" novalidate aria-busy={submitting} bind:this={form} onsubmit={submit}>
	{#if formError}
		<FormAlert title={m.auth_register_failed_title()} message={formError} />
	{/if}

	<TextField
		label={m.auth_username()}
		name="username"
		bind:value={username}
		hint={m.auth_username_hint(USERNAME_LENGTH)}
		error={errorFor('username')}
		autocomplete="username"
		autocapitalize="none"
		spellcheck="false"
		required
		oninput={() => clearServerError('username')}
	/>
	<TextField
		label={m.auth_display_name_optional()}
		name="display_name"
		bind:value={displayName}
		hint={m.auth_display_name_hint()}
		error={errorFor('displayName')}
		autocomplete="nickname"
		oninput={() => clearServerError('displayName')}
	/>
	<TextField
		label={m.auth_email()}
		name="email"
		type="email"
		bind:value={email}
		hint={m.auth_email_hint()}
		error={errorFor('email')}
		autocomplete="email"
		spellcheck="false"
		required
		oninput={() => clearServerError('email')}
	/>
	<PasswordField
		label={m.auth_password()}
		name="password"
		bind:value={password}
		bind:visible={passwordVisible}
		hint={describePasswordRules()}
		error={errorFor('password')}
		autocomplete="new-password"
		required
		oninput={() => clearServerError('password')}
	/>

	<div class="actions">
		<Button type="submit" variant="primary" pending={submitting}>
			{submitting ? m.auth_register_pending() : m.account_create()}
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
