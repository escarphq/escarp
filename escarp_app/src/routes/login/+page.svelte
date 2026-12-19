<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import Notice from '#lib/components/ui/Notice.svelte';
	import { getAccountSession } from '#lib/features/auth/account-session.svelte.ts';
	import AuthPage from '#lib/features/auth/AuthPage.svelte';
	import SignInForm from '#lib/features/auth/SignInForm.svelte';

	const session = getAccountSession();
</script>

<AuthPage title="Sign in">
	{#snippet lead()}
		<p>Sign in to contribute to Escarp. Reading needs no account.</p>
	{/snippet}

	{#if session.status === 'signed-in' && session.account}
		<Notice tone="success" title="You are signed in">
			You are signed in as {session.account.displayName}.
			<a href={resolve('/')}>Go to the homepage</a>
		</Notice>
	{:else}
		<SignInForm />
		<p><a href={resolve('/forgot-password')}>Forgot your password?</a></p>
	{/if}

	{#snippet aside()}
		<h2>New to Escarp?</h2>
		<p>Anyone can contribute. Every documentable subject has a place here.</p>
		<p><a href={resolve('/register')}>Create an account</a></p>
		<h2>No confirmation email?</h2>
		<p><a href={resolve('/verify-email/resend')}>Request a new confirmation email</a></p>
	{/snippet}
</AuthPage>
