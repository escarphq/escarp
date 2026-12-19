<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { onMount, tick } from 'svelte';
	import Button from '#lib/components/ui/Button.svelte';
	import Notice from '#lib/components/ui/Notice.svelte';
	import TextField from '#lib/components/ui/TextField.svelte';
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
			serverError = 'Enter a valid email address, such as name@example.com.';
			await focusFirstInvalidField(form);
			return;
		}
		formError = describeGeneralFailure(result.failure);
	}
</script>

<form method="post" novalidate aria-busy={submitting} bind:this={form} onsubmit={submit}>
	{#if acceptedEmail}
		<div class="confirmation" role="status" tabindex="-1" bind:this={confirmation}>
			<Notice tone="success" title="Check your email">
				If {acceptedEmail} is the confirmed address of an account, a reset link is on its way. It can
				take a few minutes to arrive and is valid for 30 minutes. Check your spam folder too.
			</Notice>
		</div>
	{/if}
	{#if formError}
		<FormAlert title="No reset link was requested" message={formError} />
	{/if}

	<TextField
		label="Email address"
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
			{submitting ? 'Sending…' : 'Send reset link'}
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
