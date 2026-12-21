<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import Button from '#lib/components/ui/Button.svelte';
	import Dialog from '#lib/components/ui/Dialog.svelte';
	import FormAlert from '#lib/features/auth/FormAlert.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { describeActionFailure } from './failures.ts';
	import type { ReportMutation } from './report-detail.svelte.ts';

	interface Props {
		remove: () => Promise<ReportMutation>;
		ondeleted: () => void;
		onoutdated: (message: string) => void;
	}

	let { remove, ondeleted, onoutdated }: Props = $props();

	let confirming = $state(false);
	let deleting = $state(false);
	let failureMessage = $state<string | null>(null);

	async function confirm(close: () => void) {
		deleting = true;
		const result = await remove();
		deleting = false;
		close();
		if (result.ok) {
			failureMessage = null;
			ondeleted();
			return;
		}
		const failure = describeActionFailure(result.failure);
		if (failure.reload) onoutdated(failure.message);
		else failureMessage = failure.message;
	}
</script>

<div class="deletion">
	<p>{m.console_reports_delete_description()}</p>
	{#if failureMessage}
		<FormAlert title={m.console_reports_delete_failed()} message={failureMessage} />
	{/if}
	<div>
		<Button onclick={() => (confirming = true)}>{m.console_reports_delete_start()}</Button>
	</div>
</div>

{#if confirming}
	<Dialog
		title={m.console_reports_delete_title()}
		description={m.console_reports_delete_warning()}
		busy={deleting}
		onclose={() => (confirming = false)}
	>
		{#snippet children(close: () => void)}
			<ul>
				<li>{m.console_reports_delete_lost_address()}</li>
				<li>{m.console_reports_delete_lost_description()}</li>
				<li>{m.console_reports_delete_lost_contact()}</li>
				<li>{m.console_reports_delete_lost_notes()}</li>
			</ul>
			<p>{m.console_reports_delete_kept()}</p>
			<div class="buttons">
				<Button onclick={close} disabled={deleting}>{m.console_reports_cancel()}</Button>
				<Button variant="primary" pending={deleting} onclick={() => void confirm(close)}>
					{m.console_reports_delete_confirm()}
				</Button>
			</div>
		{/snippet}
	</Dialog>
{/if}

<style>
	.deletion {
		display: grid;
		gap: var(--space-3);
		justify-items: start;
		max-inline-size: var(--measure-reading);
	}

	.deletion p {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	ul {
		display: grid;
		gap: var(--space-1);
		margin: 0;
		padding-inline-start: var(--space-5);
	}

	.buttons {
		display: flex;
		flex-wrap: wrap;
		justify-content: flex-end;
		gap: var(--space-2);
	}
</style>
