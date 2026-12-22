<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { Snippet } from 'svelte';
	import Button from '#lib/components/ui/Button.svelte';
	import Dialog from '#lib/components/ui/Dialog.svelte';
	import { focusFirstInvalidField } from '#lib/features/auth/focus.ts';
	import FormAlert from '#lib/features/auth/FormAlert.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import type { ActionOutcome } from './action-outcome.ts';

	interface Props {
		title: string;
		description: string;
		confirmLabel: string;
		failureTitle: string;
		run: () => Promise<ActionOutcome>;
		ondone: () => void;
		onstale?: () => void;
		onclose: () => void;
		fields?: Snippet;
	}

	let {
		title,
		description,
		confirmLabel,
		failureTitle,
		run,
		ondone,
		onstale,
		onclose,
		fields
	}: Props = $props();

	let busy = $state(false);
	let failure = $state<string | null>(null);
	let form = $state<HTMLFormElement>();

	async function confirmAction(event: SubmitEvent) {
		event.preventDefault();
		if (busy) return;
		failure = null;
		busy = true;
		const outcome = await run();
		busy = false;
		if (outcome.kind === 'done') {
			ondone();
			return;
		}
		if (outcome.kind === 'invalid') {
			await focusFirstInvalidField(form);
			return;
		}
		failure = outcome.message;
		if (outcome.stale) onstale?.();
	}
</script>

<Dialog {title} {description} {busy} {onclose}>
	{#snippet children(close)}
		<form bind:this={form} novalidate onsubmit={confirmAction}>
			{@render fields?.()}
			{#if failure}
				<FormAlert title={failureTitle} message={failure} />
			{/if}
			<div class="actions">
				<Button disabled={busy} onclick={close}>{m.console_cancel()}</Button>
				<Button type="submit" variant="primary" pending={busy}>{confirmLabel}</Button>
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
