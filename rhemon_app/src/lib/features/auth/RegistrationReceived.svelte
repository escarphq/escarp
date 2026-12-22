<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import Button from '#lib/components/ui/Button.svelte';
	import Notice from '#lib/components/ui/Notice.svelte';
	import InlineMessage from '#lib/i18n/InlineMessage.svelte';
	import { m } from '#lib/paraglide/messages.js';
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
	<Notice tone="success" title={m.auth_received_title({ username: registration.username })}>
		{m.auth_received_text()}
	</Notice>

	<section class="help" aria-labelledby="registration-help-heading">
		<h2 id="registration-help-heading">{m.auth_received_help_title()}</h2>
		<p>
			<InlineMessage message={(email: string) => m.auth_received_help_text({ email })}>
				<strong>{registration.email}</strong>
			</InlineMessage>
		</p>
		{#if resent}
			<div class="confirmation" role="status" tabindex="-1" bind:this={confirmation}>
				<Notice tone="success" title={m.auth_received_resent_title()}>
					{m.auth_received_resent_text()}
				</Notice>
			</div>
		{/if}
		{#if resendError}
			<FormAlert title={m.auth_no_email_requested()} message={resendError} />
		{/if}
		<div class="actions">
			<Button variant="secondary" pending={sending} onclick={resend}>
				{sending ? m.common_sending() : m.auth_received_resend()}
			</Button>
		</div>
	</section>
</div>

<style>
	.received {
		display: grid;
		gap: var(--space-5);
	}

	.help {
		display: grid;
		gap: var(--space-2);
		padding-block-start: var(--space-2);
		border-block-start: var(--border-width-thin) solid var(--color-border);
	}

	h2 {
		font-size: var(--font-size-md);
		line-height: var(--line-height-normal);
	}

	p {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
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
