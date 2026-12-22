<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { onMount, untrack } from 'svelte';
	import Button from '#lib/components/ui/Button.svelte';
	import TextField from '#lib/components/ui/TextField.svelte';
	import { describeGeneralFailure } from '#lib/features/auth/failures.ts';
	import { focusFirstInvalidField } from '#lib/features/auth/focus.ts';
	import FormAlert from '#lib/features/auth/FormAlert.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { checkInvitation, type InvitationCheck } from './api.ts';
	import { describeInvitationFailure } from './invitation-failures.ts';

	interface Props {
		initialCode?: string;
		problem?: string | null;
		oncheck: (code: string, check: InvitationCheck) => void;
	}

	let { initialCode = '', problem = null, oncheck }: Props = $props();

	let form = $state<HTMLFormElement>();
	let code = $state(untrack(() => initialCode));
	let submitting = $state(false);
	let fieldError = $state<string | null>(untrack(() => problem));
	let formError = $state<string | null>(null);

	async function verify() {
		if (submitting) return;
		formError = null;
		const entered = code.trim();
		if (entered.length === 0) {
			fieldError = m.invitation_code_missing();
			await focusFirstInvalidField(form);
			return;
		}

		submitting = true;
		const result = await checkInvitation(entered);
		submitting = false;

		if (result.ok) {
			oncheck(entered, result.value);
			return;
		}
		const invitationProblem = describeInvitationFailure(result.failure);
		if (invitationProblem) {
			fieldError = invitationProblem;
			await focusFirstInvalidField(form);
			return;
		}
		formError = describeGeneralFailure(result.failure);
	}

	function submit(event: SubmitEvent) {
		event.preventDefault();
		void verify();
	}

	onMount(() => {
		if (initialCode && problem === null) void verify();
	});
</script>

<form method="post" novalidate aria-busy={submitting} bind:this={form} onsubmit={submit}>
	{#if formError}
		<FormAlert title={m.invitation_check_failed_title()} message={formError} />
	{/if}

	<TextField
		label={m.invitation_code()}
		name="invitation_code"
		bind:value={code}
		hint={m.invitation_code_hint()}
		error={fieldError ?? undefined}
		autocomplete="off"
		autocapitalize="characters"
		spellcheck="false"
		required
		oninput={() => (fieldError = null)}
	/>

	<div class="actions">
		<Button type="submit" variant="primary" pending={submitting}>
			{submitting ? m.invitation_check_pending() : m.invitation_check()}
		</Button>
	</div>
</form>

<style>
	form {
		display: grid;
		gap: var(--space-5);
	}

	.actions {
		display: flex;
		padding-block-start: var(--space-2);
	}
</style>
