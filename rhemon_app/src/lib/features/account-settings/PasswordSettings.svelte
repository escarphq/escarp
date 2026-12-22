<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import Button from '#lib/components/ui/Button.svelte';
	import { getAccountSession } from '#lib/features/auth/account-session.svelte.ts';
	import { focusFirstInvalidField } from '#lib/features/auth/focus.ts';
	import FormAlert from '#lib/features/auth/FormAlert.svelte';
	import PasswordField from '#lib/features/auth/PasswordField.svelte';
	import { describePasswordRules, validateNewPassword } from '#lib/features/auth/validation.ts';
	import InlineMessage from '#lib/i18n/InlineMessage.svelte';
	import { m } from '#lib/paraglide/messages.js';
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
			(attempted && currentPassword.length === 0 ? m.settings_security_current_missing() : null)
	);
	const newError = $derived(
		serverNewError ?? (attempted ? validateNewPassword(newPassword) : null)
	);
	const confirmationError = $derived(
		attempted && confirmation !== newPassword ? m.auth_password_mismatch() : null
	);

	function describeRevokedSessions(count: number): string {
		if (count === 0) return m.settings_security_revoked_none();
		return m.settings_security_revoked({ count });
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
			serverCurrentError = m.settings_security_current_incorrect();
		} else if (isFailureCode(result.failure, 'password_unchanged')) {
			serverNewError = m.settings_security_unchanged();
		} else if (isFailureCode(result.failure, 'invalid_password')) {
			serverNewError = describePasswordRules();
		} else if (isFailureCode(result.failure, 'password_changed')) {
			failure = m.settings_security_changed_elsewhere();
			return;
		} else {
			failure = describeSettingsFailure(result.failure);
			return;
		}
		await focusFirstInvalidField(form);
	}
</script>

<SettingsPanel title={m.settings_security_title()} description={m.settings_security_description()}>
	<form method="post" novalidate aria-busy={submitting} bind:this={form} onsubmit={submit}>
		{#if failure}
			<FormAlert title={m.settings_security_failed()} message={failure} />
		{/if}
		<StatusMessage
			message={revokedSessions === null ? null : m.settings_security_changed()}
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
			label={m.settings_security_current()}
			name="current_password"
			bind:value={currentPassword}
			bind:visible={passwordsVisible}
			oninput={() => (serverCurrentError = null)}
			error={currentError ?? undefined}
			autocomplete="current-password"
			required
		/>
		<PasswordField
			label={m.auth_password_new()}
			name="new_password"
			bind:value={newPassword}
			bind:visible={passwordsVisible}
			oninput={() => (serverNewError = null)}
			error={newError ?? undefined}
			hint={describePasswordRules()}
			autocomplete="new-password"
			required
		/>
		<PasswordField
			label={m.auth_password_confirm()}
			name="new_password_confirmation"
			bind:value={confirmation}
			bind:visible={passwordsVisible}
			error={confirmationError ?? undefined}
			autocomplete="new-password"
			required
		/>

		<div class="actions">
			<Button type="submit" variant="primary" pending={submitting}>
				{submitting ? m.settings_security_pending() : m.settings_security_submit()}
			</Button>
		</div>
	</form>

	<p class="related">
		<InlineMessage message={(link: string) => m.settings_security_sessions_hint({ link })}>
			<a href={resolve('/settings/sessions')}>{m.settings_sessions_title()}</a>
		</InlineMessage>
	</p>
</SettingsPanel>

<style>
	form {
		display: grid;
		gap: var(--space-5);
		max-inline-size: var(--size-auth-column);
	}

	.actions {
		display: flex;
	}

	.related {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}
</style>
