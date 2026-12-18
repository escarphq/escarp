<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import Button from '#lib/components/ui/Button.svelte';
	import { getAccountSession } from '#lib/features/auth/account-session.svelte.ts';
	import { focusFirstInvalidField } from '#lib/features/auth/focus.ts';
	import FormAlert from '#lib/features/auth/FormAlert.svelte';
	import PasswordField from '#lib/features/auth/PasswordField.svelte';
	import { PASSWORD_RULES, validateNewPassword } from '#lib/features/auth/validation.ts';
	import { changePassword } from './api.ts';
	import { describeSettingsFailure, isFailureCode } from './failures.ts';
	import SettingsPanel from './SettingsPanel.svelte';
	import StatusMessage from './StatusMessage.svelte';

	const session = getAccountSession();

	let form = $state<HTMLFormElement>();
	let currentPassword = $state('');
	let newPassword = $state('');
	let confirmation = $state('');
	let passwordsVisible = $state(false);
	let attempted = $state(false);
	let submitting = $state(false);
	let serverCurrentError = $state<string | null>(null);
	let serverNewError = $state<string | null>(null);
	let failure = $state<string | null>(null);
	let revokedSessions = $state<number | null>(null);

	const currentError = $derived(
		serverCurrentError ??
			(attempted && currentPassword.length === 0 ? 'Enter your current password.' : null)
	);
	const newError = $derived(
		serverNewError ?? (attempted ? validateNewPassword(newPassword) : null)
	);
	const confirmationError = $derived(
		attempted && confirmation !== newPassword ? 'The passwords do not match.' : null
	);

	function describeRevokedSessions(count: number): string {
		if (count === 0) return 'No other sessions were signed in.';
		return count === 1
			? 'You were signed out of 1 other session.'
			: `You were signed out of ${count} other sessions.`;
	}

	async function submit(event: SubmitEvent) {
		event.preventDefault();
		if (submitting) return;

		attempted = true;
		serverCurrentError = null;
		serverNewError = null;
		failure = null;
		revokedSessions = null;
		if (currentError || newError || confirmationError) {
			await focusFirstInvalidField(form);
			return;
		}

		submitting = true;
		passwordsVisible = false;
		const result = await changePassword({ currentPassword, newPassword });
		submitting = false;

		if (result.ok) {
			attempted = false;
			currentPassword = '';
			newPassword = '';
			confirmation = '';
			revokedSessions = result.value;
			return;
		}
		if (isFailureCode(result.failure, 'incorrect_password')) {
			serverCurrentError = 'The current password is incorrect.';
		} else if (isFailureCode(result.failure, 'password_unchanged')) {
			serverNewError = 'Choose a password that differs from your current one.';
		} else if (isFailureCode(result.failure, 'invalid_password')) {
			serverNewError = PASSWORD_RULES;
		} else if (isFailureCode(result.failure, 'password_changed')) {
			failure = 'Your password was just changed elsewhere. Use the new password and try again.';
			return;
		} else {
			failure = describeSettingsFailure(result.failure);
			return;
		}
		await focusFirstInvalidField(form);
	}
</script>

<SettingsPanel
	title="Security"
	description="Change your password. Changing it signs you out everywhere except on this device."
>
	<form method="post" novalidate aria-busy={submitting} bind:this={form} onsubmit={submit}>
		{#if failure}
			<FormAlert title="Your password was not changed" message={failure} />
		{/if}
		<StatusMessage
			message={revokedSessions === null ? null : 'Your password was changed'}
			detail={revokedSessions === null ? null : describeRevokedSessions(revokedSessions)}
		/>

		<input
			class="visually-hidden"
			type="text"
			name="username"
			autocomplete="username"
			value={session.account?.username ?? ''}
			readonly
			tabindex="-1"
			aria-hidden="true"
		/>
		<PasswordField
			label="Current password"
			name="current_password"
			bind:value={currentPassword}
			bind:visible={passwordsVisible}
			oninput={() => (serverCurrentError = null)}
			error={currentError ?? undefined}
			autocomplete="current-password"
			required
		/>
		<PasswordField
			label="New password"
			name="new_password"
			bind:value={newPassword}
			bind:visible={passwordsVisible}
			oninput={() => (serverNewError = null)}
			error={newError ?? undefined}
			hint={PASSWORD_RULES}
			autocomplete="new-password"
			required
		/>
		<PasswordField
			label="Confirm new password"
			name="new_password_confirmation"
			bind:value={confirmation}
			bind:visible={passwordsVisible}
			error={confirmationError ?? undefined}
			autocomplete="new-password"
			required
		/>

		<div class="actions">
			<Button type="submit" variant="primary" pending={submitting}>
				{submitting ? 'Changing password…' : 'Change password'}
			</Button>
		</div>
	</form>

	<p class="related">
		To review the devices that are signed in, open <a href={resolve('/settings/sessions')}>
			Sessions
		</a>.
	</p>
</SettingsPanel>

<style>
	form {
		display: grid;
		gap: var(--space-5);
	}

	.actions {
		display: flex;
	}

	.related {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}
</style>
