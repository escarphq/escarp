<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import Notice from '#lib/components/ui/Notice.svelte';
	import { getAccountSession } from '#lib/features/auth/account-session.svelte.ts';
	import AuthPage from '#lib/features/auth/AuthPage.svelte';
	import SignInForm from '#lib/features/auth/SignInForm.svelte';
	import { m } from '#lib/paraglide/messages.js';

	const session = getAccountSession();
</script>

<AuthPage title={m.account_sign_in()}>
	{#snippet lead()}
		<p>{m.auth_login_lead()}</p>
	{/snippet}

	{#if session.status === 'signed-in' && session.account}
		<Notice tone="success" title={m.auth_login_signed_in_title()}>
			{m.auth_login_signed_in_text({ name: session.account.displayName })}
			<a href={resolve('/')}>{m.common_go_home()}</a>
		</Notice>
	{:else}
		<SignInForm />
		<p class="alternate"><a href={resolve('/forgot-password')}>{m.auth_login_forgot()}</a></p>
	{/if}

	{#snippet aside()}
		<h2>{m.auth_login_new_title()}</h2>
		<p>{m.auth_login_new_text()}</p>
		<p><a href={resolve('/register')}>{m.auth_create_account_link()}</a></p>
		<h2>{m.auth_login_no_email_title()}</h2>
		<p><a href={resolve('/verify-email/resend')}>{m.auth_resend_link()}</a></p>
	{/snippet}
</AuthPage>
