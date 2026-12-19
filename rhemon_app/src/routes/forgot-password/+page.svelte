<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import Notice from '#lib/components/ui/Notice.svelte';
	import AuthPage from '#lib/features/auth/AuthPage.svelte';
	import PasswordResetRequestForm from '#lib/features/auth/PasswordResetRequestForm.svelte';
	import { m } from '#lib/paraglide/messages.js';
</script>

<AuthPage title={m.auth_login_forgot()}>
	{#snippet lead()}
		<p>
			{m.auth_forgot_lead()}
		</p>
	{/snippet}

	<noscript>
		<Notice title={m.common_javascript_required()}>
			{m.auth_forgot_javascript()}
		</Notice>
	</noscript>
	<PasswordResetRequestForm />
	<p class="alternate">
		{m.auth_forgot_remember()} <a href={resolve('/login')}>{m.account_sign_in()}</a>
	</p>

	{#snippet aside()}
		<h2>{m.auth_forgot_new_account_title()}</h2>
		<p>{m.auth_forgot_new_account_text()}</p>
		<p><a href={resolve('/verify-email/resend')}>{m.auth_resend_link()}</a></p>
	{/snippet}
</AuthPage>

<style>
	.alternate {
		color: var(--color-text-muted);
	}
</style>
