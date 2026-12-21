<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import Button from '#lib/components/ui/Button.svelte';
	import Notice from '#lib/components/ui/Notice.svelte';
	import TextField from '#lib/components/ui/TextField.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import ChoiceOption from './ChoiceOption.svelte';

	interface Props {
		caseReference: string;
		executing: boolean;
		uncertain: boolean;
		onconfirm: () => void;
	}

	let { caseReference, executing, uncertain, onconfirm }: Props = $props();

	let understood = $state(false);
	let repeatedReference = $state('');

	const confirmed = $derived(understood && repeatedReference.trim() === caseReference);

	function submit(event: SubmitEvent) {
		event.preventDefault();
		if (confirmed && !executing) onconfirm();
	}
</script>

<form method="post" novalidate onsubmit={submit} aria-busy={executing}>
	<h4>{m.console_redaction_confirm_title()}</h4>
	<p>{m.console_redaction_confirm_text()}</p>
	{#if uncertain}
		<Notice tone="danger" title={m.console_redaction_uncertain_title()}>
			{m.console_redaction_uncertain_text()}
		</Notice>
	{/if}
	<ChoiceOption
		checked={understood}
		disabled={executing || uncertain}
		onchange={() => (understood = !understood)}
	>
		{m.console_redaction_confirm_checkbox()}
	</ChoiceOption>
	<div class="reference">
		<TextField
			label={m.console_redaction_confirm_reference({ reference: caseReference })}
			bind:value={repeatedReference}
			disabled={executing || uncertain}
			autocomplete="off"
			autocapitalize="none"
			spellcheck="false"
		/>
	</div>
	<div>
		<Button type="submit" class="remove" disabled={!confirmed} pending={executing}>
			{#if executing}
				{m.console_redaction_executing()}
			{:else if uncertain}
				{m.console_redaction_execute_again()}
			{:else}
				{m.console_redaction_execute()}
			{/if}
		</Button>
	</div>
	<p class="progress" role="status">{executing ? m.console_redaction_executing_hint() : ''}</p>
</form>

<style>
	form {
		display: grid;
		gap: var(--space-4);
		padding: var(--space-5);
		border: var(--border-width-thin) solid var(--color-danger);
		border-radius: var(--radius-md);
	}

	h4 {
		font-size: var(--font-size-lg);
	}

	.reference {
		max-inline-size: var(--size-header-search);
	}

	form :global(.remove:not(:disabled)) {
		border-color: var(--color-danger);
		color: var(--color-danger);
	}

	.progress {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	.progress:empty {
		position: absolute;
	}
</style>
