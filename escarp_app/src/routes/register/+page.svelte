<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import type { VerificationEmailRequest } from '#lib/features/auth/api.ts';
	import AuthPage from '#lib/features/auth/AuthPage.svelte';
	import { focusElement } from '#lib/features/auth/focus.ts';
	import RegistrationForm from '#lib/features/auth/RegistrationForm.svelte';
	import RegistrationReceived from '#lib/features/auth/RegistrationReceived.svelte';

	let registration = $state<VerificationEmailRequest | null>(null);
	let heading = $state<HTMLHeadingElement>();

	async function showConfirmationStep(pending: VerificationEmailRequest) {
		registration = pending;
		await focusElement(() => heading);
	}
</script>

<AuthPage
	title="Create account"
	heading={registration ? 'Check your email' : 'Create account'}
	bind:headingElement={heading}
>
	{#snippet lead()}
		{#if registration}
			<p>
				We are sending a confirmation link to <strong>{registration.email}</strong>.
			</p>
		{:else}
			<p>
				Reading Escarp never requires an account. With one, you can write and improve articles, and
				your contributions are credited to you.
			</p>
		{/if}
	{/snippet}

	{#if registration}
		<RegistrationReceived {registration} />
	{:else}
		<RegistrationForm onregistered={showConfirmationStep} />
		<p class="alternate">
			Already have an account? <a href={resolve('/login')}>Sign in</a>
		</p>
	{/if}

	{#snippet aside()}
		<h2>About accounts</h2>
		<ul>
			<li>Your username is public and appears in the revision history of every page you edit.</li>
			<li>Your email address stays private. It is used to confirm your account.</li>
			<li>Escarp shows no advertising and does not require an account to read.</li>
		</ul>
	{/snippet}
</AuthPage>

<style>
	strong {
		color: var(--color-text);
		font-weight: var(--font-weight-semibold);
		overflow-wrap: anywhere;
	}

	.alternate {
		color: var(--color-text-muted);
	}
</style>
