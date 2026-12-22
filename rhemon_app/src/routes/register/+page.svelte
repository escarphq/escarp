<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import Notice from '#lib/components/ui/Notice.svelte';
	import type { VerificationEmailRequest } from '#lib/features/auth/api.ts';
	import AuthPage from '#lib/features/auth/AuthPage.svelte';
	import { focusElement } from '#lib/features/auth/focus.ts';
	import RegistrationForm from '#lib/features/auth/RegistrationForm.svelte';
	import RegistrationReceived from '#lib/features/auth/RegistrationReceived.svelte';
	import InvitationSignUp from '#lib/features/instance-access/InvitationSignUp.svelte';
	import InlineMessage from '#lib/i18n/InlineMessage.svelte';
	import { m } from '#lib/paraglide/messages.js';

	const mode = $derived(page.data.instance?.registration ?? 'open');

	let registration = $state<VerificationEmailRequest | null>(null);
	let heading = $state<HTMLHeadingElement>();

	async function showConfirmationStep(pending: VerificationEmailRequest) {
		registration = pending;
		await focusElement(() => heading);
	}
</script>

{#snippet about()}
	<h2>{m.auth_register_about_title()}</h2>
	<ul>
		<li>{m.auth_register_about_username()}</li>
		<li>{m.auth_register_about_email()}</li>
		<li>{m.auth_register_about_advertising()}</li>
	</ul>
{/snippet}

{#if mode === 'closed'}
	<AuthPage title={m.account_create()} heading={m.registration_closed_title()}>
		<Notice title={m.registration_closed_title()}>
			{m.registration_closed()}
			<a href={resolve('/login')}>{m.account_sign_in()}</a>
		</Notice>
	</AuthPage>
{:else if mode === 'invitation_only'}
	<InvitationSignUp title={m.account_create()} heading={m.invitation_enter_title()} notes={about}>
		{#snippet introduction()}
			<p>{m.invitation_required()}</p>
		{/snippet}
	</InvitationSignUp>
{:else}
	<AuthPage
		title={m.account_create()}
		heading={registration ? m.auth_register_check_email() : m.account_create()}
		bind:headingElement={heading}
	>
		{#snippet lead()}
			{#if registration}
				<p>
					<InlineMessage message={(email: string) => m.auth_register_sending({ email })}>
						<strong>{registration.email}</strong>
					</InlineMessage>
				</p>
			{:else}
				<p>
					{m.auth_register_lead()}
				</p>
			{/if}
		{/snippet}

		{#if registration}
			<RegistrationReceived {registration} />
		{:else}
			<RegistrationForm onregistered={showConfirmationStep} />
			<p class="alternate">
				{m.auth_register_have_account()} <a href={resolve('/login')}>{m.account_sign_in()}</a>
			</p>
		{/if}

		{#snippet aside()}
			{@render about()}
		{/snippet}
	</AuthPage>
{/if}

<style>
	strong {
		color: var(--color-text);
		font-weight: var(--font-weight-semibold);
		overflow-wrap: anywhere;
	}
</style>
