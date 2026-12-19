<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { onMount } from 'svelte';
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import Notice from '#lib/components/ui/Notice.svelte';
	import { getAccountSession } from './account-session.svelte.ts';
	import AuthPage from './AuthPage.svelte';
	import { focusElement } from './focus.ts';
	import NewPasswordForm from './NewPasswordForm.svelte';
	import { readVerificationToken as readResetToken } from './verification-token.ts';

	type PasswordResetStep =
		| { kind: 'reading' }
		| { kind: 'missing' }
		| { kind: 'malformed' }
		| { kind: 'ready'; token: string }
		| { kind: 'reset' }
		| { kind: 'rejected' };

	const HEADINGS: Record<PasswordResetStep['kind'], string> = {
		reading: 'Choose a new password',
		missing: 'Open the link in your email',
		malformed: 'This link is incomplete',
		ready: 'Choose a new password',
		reset: 'Your password was reset',
		rejected: 'This link can no longer be used'
	};

	const session = getAccountSession();

	let step = $state<PasswordResetStep>({ kind: 'reading' });
	let submitting = $state(false);
	let heading = $state<HTMLHeadingElement>();

	onMount(captureLinkFromAddress);

	function captureLinkFromAddress() {
		const reading = readResetToken(window.location.hash);
		if (reading.kind === 'missing') {
			if (step.kind === 'reading') step = reading;
			return;
		}
		removeLinkFromAddress();
		if (submitting) return;
		step = reading.kind === 'found' ? { kind: 'ready', token: reading.token } : reading;
	}

	function removeLinkFromAddress() {
		goto(resolve('/reset-password'), { replace: true }).catch((error: unknown) => {
			console.error('The reset link could not be removed from the address bar.', error);
		});
	}

	async function showSuccess() {
		step = { kind: 'reset' };
		await focusElement(() => heading);
		await session.refresh();
	}

	async function showRejection() {
		step = { kind: 'rejected' };
		await focusElement(() => heading);
	}
</script>

<svelte:window onhashchange={captureLinkFromAddress} />

<AuthPage title="Reset password" heading={HEADINGS[step.kind]} bind:headingElement={heading}>
	{#snippet lead()}
		{#if step.kind === 'reading' || step.kind === 'ready'}
			<p>Resetting your password signs you out on every device.</p>
		{:else if step.kind === 'missing'}
			<p>
				To choose a new password, open the link in the email we sent you. The link takes you back to
				this page. If you reloaded the page, open the link again.
			</p>
		{:else if step.kind === 'malformed'}
			<p>
				The reset link seems to be cut off. Copy the complete link from the email into your browser,
				or request a new one.
			</p>
		{:else if step.kind === 'reset'}
			<p>You were signed out on every device. Sign in with your new password.</p>
		{:else if step.kind === 'rejected'}
			<p>
				Reset links work only once and expire after 30 minutes. If you already chose a new password
				with this link, sign in with it. Otherwise, request a new link.
			</p>
		{/if}
	{/snippet}

	<noscript>
		<Notice title="JavaScript is required">
			Turn on JavaScript in your browser and reload this page to choose a new password. Your link
			has not been used.
		</Notice>
	</noscript>

	{#if step.kind === 'ready'}
		<NewPasswordForm
			token={step.token}
			bind:submitting
			onreset={showSuccess}
			onrejected={showRejection}
		/>
	{:else if step.kind === 'reset'}
		<p><a href={resolve('/login')}>Sign in</a></p>
	{:else if step.kind !== 'reading'}
		<p class="links">
			<a href={resolve('/forgot-password')}>Request a new link</a>
			<a href={resolve('/login')}>Sign in</a>
		</p>
	{/if}
</AuthPage>

<style>
	.links {
		display: flex;
		flex-wrap: wrap;
		gap: var(--space-2) var(--space-5);
	}
</style>
