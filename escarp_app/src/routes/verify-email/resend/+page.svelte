<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import AuthPage from '#lib/features/auth/AuthPage.svelte';
	import ResendVerificationForm from '#lib/features/auth/ResendVerificationForm.svelte';
	import { m } from '#lib/paraglide/messages.js';
</script>

<AuthPage title={m.auth_resend_title()}>
	{#snippet lead()}
		<p>
			{m.auth_resend_lead()}
		</p>
	{/snippet}

	<ResendVerificationForm />
	<p class="alternate">
		{m.auth_resend_confirmed()} <a href={resolve('/login')}>{m.account_sign_in()}</a>
	</p>
</AuthPage>

<style>
	.alternate {
		color: var(--color-text-muted);
	}
</style>
