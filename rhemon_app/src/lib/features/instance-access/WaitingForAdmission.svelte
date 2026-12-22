<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { invalidateAll } from '$app/navigation';
	import { resolve } from '$app/paths';
	import Button from '#lib/components/ui/Button.svelte';
	import { getAccountSession } from '#lib/features/auth/account-session.svelte.ts';
	import AuthPage from '#lib/features/auth/AuthPage.svelte';
	import { describeGeneralFailure } from '#lib/features/auth/failures.ts';
	import FormAlert from '#lib/features/auth/FormAlert.svelte';
	import { m } from '#lib/paraglide/messages.js';

	const session = getAccountSession();

	let signOutError = $state<string | null>(null);

	async function signOut() {
		signOutError = null;
		const result = await session.signOut();
		if (!result.ok) {
			signOutError = describeGeneralFailure(result.failure);
			return;
		}
		await invalidateAll();
	}
</script>

<AuthPage title={m.access_waiting_title()}>
	{#snippet lead()}
		{#if session.account}
			<p>{m.access_waiting_signed_in({ name: session.account.displayName })}</p>
		{/if}
		<p>{m.access_waiting_text()}</p>
	{/snippet}

	{#if signOutError}
		<FormAlert title={m.access_sign_out_failed_title()} message={signOutError} />
	{/if}

	<section class="account" aria-labelledby="waiting-account">
		<h2 id="waiting-account">{m.access_waiting_account_title()}</h2>
		<ul>
			<li><a href={resolve('/settings/account')}>{m.settings_account_title()}</a></li>
			<li><a href={resolve('/settings/security')}>{m.settings_security_title()}</a></li>
			<li><a href={resolve('/settings/sessions')}>{m.settings_sessions_title()}</a></li>
		</ul>
	</section>

	<div>
		<Button variant="secondary" pending={session.signingOut} onclick={signOut}>
			{m.account_sign_out()}
		</Button>
	</div>
</AuthPage>

<style>
	.account {
		display: grid;
		gap: var(--space-2);
	}

	h2 {
		font-size: var(--font-size-lg);
		font-weight: var(--font-weight-semibold);
	}

	ul {
		display: grid;
		gap: var(--space-1);
		padding-inline-start: var(--space-4);
	}
</style>
