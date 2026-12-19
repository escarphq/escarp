<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import Button from '#lib/components/ui/Button.svelte';
	import Notice from '#lib/components/ui/Notice.svelte';
	import { requestVerificationEmail, type VerificationEmailRequest } from './api.ts';
	import { describeGeneralFailure } from './failures.ts';
	import { focusElement } from './focus.ts';
	import FormAlert from './FormAlert.svelte';

	interface Props {
		registration: VerificationEmailRequest;
	}

	let { registration }: Props = $props();

	let sending = $state(false);
	let resent = $state(false);
	let resendError = $state<string | null>(null);
	let confirmation = $state<HTMLElement>();

	async function resend() {
		if (sending) return;
		sending = true;
		resent = false;
		resendError = null;
		const result = await requestVerificationEmail(registration);
		sending = false;
		if (result.ok) {
			resent = true;
			await focusElement(() => confirmation);
		} else {
			resendError = describeGeneralFailure(result.failure);
		}
	}
</script>

<div class="received">
	<Notice tone="success" title="Account created for {registration.username}">
		Open the link in the email to activate your account. If you do not confirm it, the registration
		is removed automatically after a while.
	</Notice>

	<section class="help" aria-labelledby="registration-help-heading">
		<h2 id="registration-help-heading">No email?</h2>
		<p>
			It can take a few minutes to arrive. Check your spam folder, and make sure
			<strong>{registration.email}</strong> is spelled correctly.
		</p>
		{#if resent}
			<div class="confirmation" role="status" tabindex="-1" bind:this={confirmation}>
				<Notice tone="success" title="Email requested">
					A new confirmation link is on its way. Links you received earlier stay valid.
				</Notice>
			</div>
		{/if}
		{#if resendError}
			<FormAlert title="No email was requested" message={resendError} />
		{/if}
		<div class="actions">
			<Button variant="secondary" pending={sending} onclick={resend}>
				{sending ? 'Sending…' : 'Send the email again'}
			</Button>
		</div>
	</section>
</div>

<style>
	.received {
		display: grid;
		gap: var(--space-6);
	}

	.help {
		display: grid;
		gap: var(--space-3);
	}

	h2 {
		font-size: var(--font-size-lg);
	}

	p {
		color: var(--color-text-muted);
	}

	strong {
		color: var(--color-text);
		font-weight: var(--font-weight-semibold);
		overflow-wrap: anywhere;
	}

	.confirmation:focus {
		outline: none;
	}

	.actions {
		display: flex;
		padding-block-start: var(--space-2);
	}
</style>
