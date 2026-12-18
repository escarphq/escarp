<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import type { ApiFailure } from '#lib/api/client.ts';
	import Button from '#lib/components/ui/Button.svelte';
	import Notice from '#lib/components/ui/Notice.svelte';
	import TextField from '#lib/components/ui/TextField.svelte';
	import { getAccountSession } from './account-session.svelte.ts';
	import { signIn } from './api.ts';
	import { describeGeneralFailure } from './failures.ts';
	import { focusFirstInvalidField } from './focus.ts';
	import FormAlert from './FormAlert.svelte';
	import PasswordField from './PasswordField.svelte';

	type SignInFailure =
		{ kind: 'credentials' } | { kind: 'unverified' } | { kind: 'general'; message: string };

	const session = getAccountSession();

	let form = $state<HTMLFormElement>();
	let identifier = $state('');
	let password = $state('');
	let passwordVisible = $state(false);
	let attempted = $state(false);
	let submitting = $state(false);
	let failure = $state<SignInFailure | null>(null);

	const identifierError = $derived(
		attempted && identifier.trim().length === 0 ? 'Enter your username or email address.' : null
	);
	const passwordError = $derived(
		attempted && password.length === 0 ? 'Enter your password.' : null
	);

	function classifyFailure(apiFailure: ApiFailure): SignInFailure {
		if (apiFailure.kind === 'error' && apiFailure.code === 'invalid_credentials') {
			return { kind: 'credentials' };
		}
		if (apiFailure.kind === 'error' && apiFailure.code === 'email_not_verified') {
			return { kind: 'unverified' };
		}
		return { kind: 'general', message: describeGeneralFailure(apiFailure) };
	}

	async function submit(event: SubmitEvent) {
		event.preventDefault();
		if (submitting) return;

		attempted = true;
		failure = null;
		if (identifierError || passwordError) {
			await focusFirstInvalidField(form);
			return;
		}

		submitting = true;
		passwordVisible = false;
		const result = await signIn({ identifier: identifier.trim(), password });

		if (result.ok) {
			password = '';
			session.signedIn(result.account);
			await goto(resolve('/'));
			return;
		}

		submitting = false;
		failure = classifyFailure(result.failure);
	}
</script>

<form method="post" novalidate aria-busy={submitting} bind:this={form} onsubmit={submit}>
	{#if failure?.kind === 'credentials'}
		<FormAlert
			title="You are not signed in"
			message="The username, email address or password is incorrect."
		/>
	{:else if failure?.kind === 'unverified'}
		<div role="alert">
			<Notice tone="danger" title="Confirm your email address first">
				Open the link in the confirmation email to activate your account.
				<a href={resolve('/verify-email/resend')}>Request a new confirmation email</a>
			</Notice>
		</div>
	{:else if failure?.kind === 'general'}
		<FormAlert title="You are not signed in" message={failure.message} />
	{/if}

	<TextField
		label="Username or email address"
		name="identifier"
		bind:value={identifier}
		error={identifierError ?? undefined}
		autocomplete="username"
		autocapitalize="none"
		spellcheck="false"
		required
	/>
	<PasswordField
		label="Password"
		name="password"
		bind:value={password}
		bind:visible={passwordVisible}
		error={passwordError ?? undefined}
		autocomplete="current-password"
		required
	/>

	<div class="actions">
		<Button type="submit" variant="primary" pending={submitting}>
			{submitting ? 'Signing in…' : 'Sign in'}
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
