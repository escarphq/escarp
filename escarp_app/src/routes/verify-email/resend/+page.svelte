<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import AuthPage from '#lib/features/auth/AuthPage.svelte';
	import ResendVerificationForm from '#lib/features/auth/ResendVerificationForm.svelte';
</script>

<AuthPage title="Resend confirmation email">
	{#snippet lead()}
		<p>
			Enter the username and email address of your new account. If the account still awaits
			confirmation, we send you a new link.
		</p>
	{/snippet}

	<ResendVerificationForm />
	<p class="alternate">
		Already confirmed? <a href={resolve('/login')}>Sign in</a>
	</p>
</AuthPage>

<style>
	.alternate {
		color: var(--color-text-muted);
	}
</style>
