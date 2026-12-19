<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { onMount } from 'svelte';
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import Notice from '#lib/components/ui/Notice.svelte';
	import { m } from '#lib/paraglide/messages.js';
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

	const HEADINGS: Record<PasswordResetStep['kind'], () => string> = {
		reading: m.auth_reset_heading_ready,
		missing: m.auth_reset_heading_missing,
		malformed: m.auth_link_incomplete,
		ready: m.auth_reset_heading_ready,
		reset: m.auth_reset_heading_done,
		rejected: m.auth_link_unusable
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

<AuthPage
	title={m.auth_reset_title()}
	heading={HEADINGS[step.kind]()}
	bind:headingElement={heading}
>
	{#snippet lead()}
		{#if step.kind === 'reading' || step.kind === 'ready'}
			<p>{m.auth_reset_text_ready()}</p>
		{:else if step.kind === 'missing'}
			<p>
				{m.auth_reset_text_missing()}
			</p>
		{:else if step.kind === 'malformed'}
			<p>
				{m.auth_reset_text_malformed()}
			</p>
		{:else if step.kind === 'reset'}
			<p>{m.auth_reset_text_done()}</p>
		{:else if step.kind === 'rejected'}
			<p>
				{m.auth_reset_text_rejected()}
			</p>
		{/if}
	{/snippet}

	<noscript>
		<Notice title={m.common_javascript_required()}>
			{m.auth_reset_javascript()}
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
		<p><a href={resolve('/login')}>{m.account_sign_in()}</a></p>
	{:else if step.kind !== 'reading'}
		<p class="links">
			<a href={resolve('/forgot-password')}>{m.auth_reset_request_link()}</a>
			<a href={resolve('/login')}>{m.account_sign_in()}</a>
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
