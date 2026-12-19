<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { onMount } from 'svelte';
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import type { ApiFailure } from '#lib/api/client.ts';
	import Button from '#lib/components/ui/Button.svelte';
	import { m } from '#lib/paraglide/messages.js';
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

	const HEADINGS: Record<Verification['kind'], () => string> = {
		reading: m.auth_verify_heading,
		missing: m.auth_verify_heading,
		malformed: m.auth_link_incomplete,
		ready: m.auth_verify_heading,
		confirming: m.auth_verify_heading,
		verified: m.auth_verify_heading_done,
		expired: m.auth_link_unusable,
		taken: m.auth_verify_heading_taken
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
	title={m.auth_verify_title()}
	heading={HEADINGS[verification.kind]()}
	bind:headingElement={heading}
>
	{#snippet lead()}
		{#if verification.kind === 'reading'}
			<p>{m.auth_verify_text_reading()}</p>
		{:else if verification.kind === 'missing'}
			<p>
				{m.auth_verify_text_missing()}
			</p>
		{:else if verification.kind === 'malformed'}
			<p>
				{m.auth_verify_text_malformed()}
			</p>
		{:else if verification.kind === 'ready' || verification.kind === 'confirming'}
			<p>{m.auth_verify_text_ready()}</p>
		{:else if verification.kind === 'verified'}
			<p>{m.auth_verify_text_done()}</p>
		{:else if verification.kind === 'expired'}
			<p>
				{m.auth_verify_text_expired()}
			</p>
		{:else if verification.kind === 'taken'}
			<p>
				{m.auth_verify_text_taken()}
			</p>
		{/if}
	{/snippet}

	{#if verification.kind === 'ready' || verification.kind === 'confirming'}
		{@const token = verification.token}
		<div class="confirmation">
			{#if verification.kind === 'ready' && verification.retryMessage}
				<FormAlert title={m.auth_verify_failed_title()} message={verification.retryMessage} />
			{/if}
			<div>
				<Button
					variant="primary"
					pending={verification.kind === 'confirming'}
					onclick={() => verification.kind === 'ready' && confirm(token)}
				>
					{verification.kind === 'confirming' ? m.auth_verify_pending() : m.auth_verify_title()}
				</Button>
			</div>
		</div>
	{:else if verification.kind === 'verified'}
		<p class="links">
			<a href={resolve('/login')}>{m.account_sign_in()}</a>
			<a href={resolve('/')}>{m.common_go_home()}</a>
		</p>
	{:else if verification.kind === 'missing' || verification.kind === 'malformed' || verification.kind === 'expired'}
		<p class="links">
			<a href={resolve('/verify-email/resend')}>{m.auth_resend_link()}</a>
		</p>
	{:else if verification.kind === 'taken'}
		<p class="links">
			<a href={resolve('/register')}>{m.auth_create_account_link()}</a>
			<a href={resolve('/login')}>{m.account_sign_in()}</a>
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
