<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import Notice from '#lib/components/ui/Notice.svelte';
	import AuthPage from '#lib/features/auth/AuthPage.svelte';
	import PasswordResetRequestForm from '#lib/features/auth/PasswordResetRequestForm.svelte';
</script>

<AuthPage title="Forgot your password?">
	{#snippet lead()}
		<p>
			Enter the email address of your account. We send you a link that lets you choose a new
			password.
		</p>
	{/snippet}

	<noscript>
		<Notice title="JavaScript is required">
			Turn on JavaScript in your browser and reload this page to request a reset link.
		</Notice>
	</noscript>
	<PasswordResetRequestForm />
	<p class="alternate">
		Remember your password? <a href={resolve('/login')}>Sign in</a>
	</p>

	{#snippet aside()}
		<h2>New account?</h2>
		<p>Reset links are only sent to confirmed email addresses.</p>
		<p><a href={resolve('/verify-email/resend')}>Request a new confirmation email</a></p>
	{/snippet}
</AuthPage>

<style>
	.alternate {
		color: var(--color-text-muted);
	}
</style>
