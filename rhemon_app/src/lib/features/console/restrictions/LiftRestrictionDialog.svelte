<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import Button from '#lib/components/ui/Button.svelte';
	import Dialog from '#lib/components/ui/Dialog.svelte';
	import TextArea from '#lib/components/ui/TextArea.svelte';
	import FormAlert from '#lib/features/auth/FormAlert.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { describeNoteProblem, normalizeNote, readRejectedField } from '../notice/notice.ts';
	import { liftRestriction, type Restriction } from './api.ts';
	import { describeRestrictionFailure } from './failures.ts';

	interface Props {
		restriction: Restriction;
		onlifted: () => void;
		onclose: () => void;
	}

	let { restriction, onlifted, onclose }: Props = $props();

	let note = $state('');
	let noteError = $state<string>();
	let failure = $state<string | null>(null);
	let lifting = $state(false);

	async function lift(event: SubmitEvent) {
		event.preventDefault();
		if (lifting) return;
		failure = null;
		noteError = describeNoteProblem(note);
		if (noteError) return;
		lifting = true;
		const result = await liftRestriction(restriction.id, normalizeNote(note));
		lifting = false;
		if (result.ok) {
			onlifted();
			return;
		}
		noteError = readRejectedField(result.failure)?.internal_note;
		if (!noteError) failure = describeRestrictionFailure(result.failure).message;
	}
</script>

<Dialog
	title={m.console_restriction_lift_title({ username: restriction.identity.username })}
	description={m.console_restriction_lift_text()}
	busy={lifting}
	{onclose}
>
	{#snippet children(close)}
		<form novalidate onsubmit={lift}>
			<TextArea
				label={m.console_notice_internal_label()}
				hint={m.console_notice_internal_hint()}
				bind:value={note}
				dir="auto"
				error={noteError}
			/>
			{#if failure}
				<FormAlert title={m.console_restriction_lift_failed()} message={failure} />
			{/if}
			<div class="actions">
				<Button disabled={lifting} onclick={close}>{m.console_cancel()}</Button>
				<Button type="submit" variant="primary" pending={lifting}>
					{m.console_restriction_lift()}
				</Button>
			</div>
		</form>
	{/snippet}
</Dialog>

<style>
	form {
		display: grid;
		gap: var(--space-4);
	}

	.actions {
		display: flex;
		flex-wrap: wrap;
		justify-content: flex-end;
		gap: var(--space-2);
	}
</style>
