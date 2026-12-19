<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { onMount } from 'svelte';
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import type { ApiFailure } from '#lib/api/client.ts';
	import Button from '#lib/components/ui/Button.svelte';
	import { confirmEmailVerification } from './api.ts';
	import AuthPage from './AuthPage.svelte';
	import { describeGeneralFailure } from './failures.ts';
	import { focusElement } from './focus.ts';
	import FormAlert from './FormAlert.svelte';
	import { containsVerificationToken, readVerificationToken } from './verification-token.ts';

	type Verification =
		| { kind: 'reading' }
		| { kind: 'missing' }
		| { kind: 'malformed' }
		| { kind: 'ready'; token: string; retryMessage: string | null }
		| { kind: 'confirming'; token: string }
		| { kind: 'verified' }
		| { kind: 'expired' }
		| { kind: 'taken' };

	const HEADINGS: Record<Verification['kind'], string> = {
		reading: 'Confirm your email address',
		missing: 'Confirm your email address',
		malformed: 'This link is incomplete',
		ready: 'Confirm your email address',
		confirming: 'Confirm your email address',
		verified: 'Email address confirmed',
		expired: 'This link can no longer be used',
		taken: 'This email address is already in use'
	};

	let verification = $state<Verification>({ kind: 'reading' });
	let heading = $state<HTMLHeadingElement>();

	onMount(captureLinkFromAddress);

	function captureLinkFromHashChange() {
		if (verification.kind === 'confirming') return;
		if (containsVerificationToken(window.location.hash)) captureLinkFromAddress();
	}

	function captureLinkFromAddress() {
		const reading = readVerificationToken(window.location.hash);
		verification =
			reading.kind === 'found'
				? { kind: 'ready', token: reading.token, retryMessage: null }
				: reading;
		if (window.location.hash) {
			goto(resolve('/verify-email'), { replace: true }).catch((error: unknown) => {
				console.error('The confirmation link could not be removed from the address bar.', error);
			});
		}
	}

	async function confirm(token: string) {
		verification = { kind: 'confirming', token };
		const result = await confirmEmailVerification(token);
		if (result.ok) {
			verification = { kind: 'verified' };
		} else {
			verification = verificationAfterFailure(token, result.failure);
		}
		await focusElement(() => heading);
	}

	function verificationAfterFailure(token: string, failure: ApiFailure): Verification {
		if (failure.kind === 'error' && failure.code === 'invalid_token') return { kind: 'expired' };
		if (failure.kind === 'error' && failure.code === 'email_address_taken')
			return { kind: 'taken' };
		return { kind: 'ready', token, retryMessage: describeGeneralFailure(failure) };
	}
</script>

<svelte:window onhashchange={captureLinkFromHashChange} />

<AuthPage
	title="Confirm email address"
	heading={HEADINGS[verification.kind]}
	bind:headingElement={heading}
>
	{#snippet lead()}
		{#if verification.kind === 'reading'}
			<p>Reading the confirmation link…</p>
		{:else if verification.kind === 'missing'}
			<p>
				To confirm your email address, open the link in the confirmation email we sent you. The link
				takes you back to this page.
			</p>
		{:else if verification.kind === 'malformed'}
			<p>
				The confirmation link seems to be cut off. Copy the complete link from the email into your
				browser, or request a new email.
			</p>
		{:else if verification.kind === 'ready' || verification.kind === 'confirming'}
			<p>Confirm that this email address belongs to you to activate your new Escarp account.</p>
		{:else if verification.kind === 'verified'}
			<p>Your account is active. Thank you for joining Escarp.</p>
		{:else if verification.kind === 'expired'}
			<p>
				Confirmation links can be used only once and expire after a while. If you already confirmed
				your address, your account is active. Otherwise, request a new email.
			</p>
		{:else if verification.kind === 'taken'}
			<p>
				Another account has already confirmed this email address. Create your account with a
				different address, or use the account that confirmed it.
			</p>
		{/if}
	{/snippet}

	{#if verification.kind === 'ready' || verification.kind === 'confirming'}
		{@const token = verification.token}
		<div class="confirmation">
			{#if verification.kind === 'ready' && verification.retryMessage}
				<FormAlert
					title="Your email address was not confirmed"
					message={verification.retryMessage}
				/>
			{/if}
			<div>
				<Button
					variant="primary"
					pending={verification.kind === 'confirming'}
					onclick={() => verification.kind === 'ready' && confirm(token)}
				>
					{verification.kind === 'confirming' ? 'Confirming…' : 'Confirm email address'}
				</Button>
			</div>
		</div>
	{:else if verification.kind === 'verified'}
		<p class="links">
			<a href={resolve('/login')}>Sign in</a>
			<a href={resolve('/')}>Go to the homepage</a>
		</p>
	{:else if verification.kind === 'missing' || verification.kind === 'malformed' || verification.kind === 'expired'}
		<p class="links">
			<a href={resolve('/verify-email/resend')}>Request a new confirmation email</a>
		</p>
	{:else if verification.kind === 'taken'}
		<p class="links">
			<a href={resolve('/register')}>Create an account</a>
			<a href={resolve('/login')}>Sign in</a>
		</p>
	{/if}
</AuthPage>

<style>
	.confirmation {
		display: grid;
		gap: var(--space-5);
	}

	.links {
		display: flex;
		flex-wrap: wrap;
		gap: var(--space-2) var(--space-5);
	}
</style>
