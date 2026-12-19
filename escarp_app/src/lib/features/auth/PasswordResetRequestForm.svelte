<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { onMount, tick } from 'svelte';
	import Button from '#lib/components/ui/Button.svelte';
	import Notice from '#lib/components/ui/Notice.svelte';
	import TextField from '#lib/components/ui/TextField.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { requestPasswordReset } from './api.ts';
	import { describeGeneralFailure } from './failures.ts';
	import { focusFirstInvalidField } from './focus.ts';
	import FormAlert from './FormAlert.svelte';
	import { validateEmailAddress } from './validation.ts';

	let form = $state<HTMLFormElement>();
	let email = $state('');
	let interactive = $state(false);
	let attempted = $state(false);
	let submitting = $state(false);
	let serverError = $state<string | null>(null);
	let formError = $state<string | null>(null);
	let acceptedEmail = $state<string | null>(null);
	let confirmation = $state<HTMLElement>();

	const emailError = $derived(
		(attempted ? validateEmailAddress(email) : null) ?? serverError ?? undefined
	);

	onMount(() => {
		interactive = true;
	});

	async function submit(event: SubmitEvent) {
		event.preventDefault();
		if (submitting) return;

		attempted = true;
		serverError = null;
		formError = null;
		acceptedEmail = null;
		if (emailError) {
			await focusFirstInvalidField(form);
			return;
		}

		submitting = true;
		const trimmedEmail = email.trim();
		const result = await requestPasswordReset(trimmedEmail);
		submitting = false;

		if (result.ok) {
			acceptedEmail = trimmedEmail;
			await tick();
			confirmation?.focus();
			return;
		}
		if (result.failure.kind === 'error' && result.failure.code === 'invalid_email') {
			serverError = m.auth_email_invalid();
			await focusFirstInvalidField(form);
			return;
		}
		formError = describeGeneralFailure(result.failure);
	}
</script>

<form method="post" novalidate aria-busy={submitting} bind:this={form} onsubmit={submit}>
	{#if acceptedEmail}
		<div class="confirmation" role="status" tabindex="-1" bind:this={confirmation}>
			<Notice tone="success" title={m.auth_register_check_email()}>
				{m.auth_forgot_accepted_text({ email: acceptedEmail })}
			</Notice>
		</div>
	{/if}
	{#if formError}
		<FormAlert title={m.auth_forgot_failed_title()} message={formError} />
	{/if}

	<TextField
		label={m.auth_email()}
		name="email"
		type="email"
		bind:value={email}
		error={emailError}
		autocomplete="email"
		spellcheck="false"
		required
		oninput={() => (serverError = null)}
	/>

	<div class="actions">
		<Button type="submit" variant="primary" disabled={!interactive} pending={submitting}>
			{submitting ? m.common_sending() : m.auth_forgot_submit()}
		</Button>
	</div>
</form>

<style>
	form {
		display: grid;
		gap: var(--space-5);
	}

	.confirmation {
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
