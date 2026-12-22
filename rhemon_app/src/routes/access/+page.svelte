<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import Notice from '#lib/components/ui/Notice.svelte';
	import RetryButton from '#lib/components/ui/RetryButton.svelte';
	import AuthPage from '#lib/features/auth/AuthPage.svelte';
	import SignInForm from '#lib/features/auth/SignInForm.svelte';
	import { resolveHelpEntryPath } from '#lib/features/help/links.ts';
	import InvitationSignUp from '#lib/features/instance-access/InvitationSignUp.svelte';
	import WaitingForAdmission from '#lib/features/instance-access/WaitingForAdmission.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	const registration = $derived(data.instance?.registration ?? 'closed');
</script>

<svelte:head>
	<meta name="robots" content="noindex" />
</svelte:head>

{#snippet signIn()}
	<section class="sign-in" aria-labelledby="access-sign-in">
		<h2 id="access-sign-in">{m.access_sign_in_title()}</h2>
		<SignInForm />
		<p class="alternate"><a href={resolve('/forgot-password')}>{m.auth_login_forgot()}</a></p>
	</section>
{/snippet}

{#snippet notes()}
	<p>
		<a href={resolveHelpEntryPath({ kind: 'article', slug: 'private-alpha' })}>
			{m.access_private_alpha_link()}
		</a>
	</p>
	{#if registration === 'open'}
		<p>{m.access_open_registration()}</p>
		<p><a href={resolve('/register')}>{m.auth_create_account_link()}</a></p>
	{/if}
	<p><a href={resolve('/verify-email/resend')}>{m.auth_resend_link()}</a></p>
{/snippet}

{#if data.admission === 'waiting'}
	<WaitingForAdmission />
{:else if data.admission === 'unavailable'}
	<AuthPage title={m.access_title()} heading={m.access_heading()}>
		<div role="alert">
			<Notice tone="danger" title={m.access_unavailable_title()}>
				{m.access_unavailable_text()}
				<RetryButton />
			</Notice>
		</div>
	</AuthPage>
{:else if registration === 'closed'}
	<AuthPage title={m.access_title()} heading={m.access_heading()} aside={notes}>
		{#snippet lead()}
			<p>{m.access_lead_closed()}</p>
		{/snippet}
		{@render signIn()}
	</AuthPage>
{:else}
	<InvitationSignUp
		title={m.access_title()}
		heading={m.access_heading()}
		codeHeading={m.access_invitation_title()}
		start={signIn}
		{notes}
	>
		{#snippet introduction()}
			<p>{m.access_lead()}</p>
		{/snippet}
	</InvitationSignUp>
{/if}

<style>
	.sign-in {
		display: grid;
		gap: var(--space-4);
	}

	h2 {
		font-size: var(--font-size-lg);
		font-weight: var(--font-weight-semibold);
	}

	.alternate {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}
</style>
