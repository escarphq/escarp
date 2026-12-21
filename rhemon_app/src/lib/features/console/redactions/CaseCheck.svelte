<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { tick } from 'svelte';
	import Button from '#lib/components/ui/Button.svelte';
	import LoadFailure from '#lib/features/account-settings/LoadFailure.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { checkRedactionCase, type RedactionCaseCheck } from './case-check.ts';
	import CaseCheckResult from './CaseCheckResult.svelte';
	import { describeCaseCheckFailure } from './failures.ts';

	interface Props {
		caseReference: string;
	}

	let { caseReference }: Props = $props();

	let running = $state(false);
	let check = $state.raw<RedactionCaseCheck | null>(null);
	let failure = $state<string | null>(null);
	let region = $state<HTMLElement>();

	async function run() {
		if (running) return;
		running = true;
		check = null;
		failure = null;
		const outcome = await checkRedactionCase(caseReference);
		running = false;
		if (outcome.ok) check = outcome.value;
		else failure = describeCaseCheckFailure(outcome.failure);
		await tick();
		region?.focus();
	}
</script>

<section class="check" aria-labelledby="case-check-heading" aria-busy={running}>
	<h3 id="case-check-heading">
		{m.console_redaction_case_check_title({ reference: caseReference })}
	</h3>
	<p class="hint">{m.console_redaction_case_check_hint()}</p>
	<div class="start">
		<Button onclick={() => void run()} pending={running}>
			{m.console_redaction_case_check_start()}
		</Button>
	</div>
	<div class="outcome" role="status" tabindex="-1" bind:this={region}>
		{#if running}
			<p class="hint">{m.console_redaction_case_check_running()}</p>
		{:else if failure !== null}
			<LoadFailure
				title={m.console_redaction_case_check_failed()}
				message={failure}
				onretry={() => void run()}
			/>
		{:else if check !== null}
			<CaseCheckResult {check} />
		{/if}
	</div>
</section>

<style>
	.check {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		gap: var(--space-3);
		padding-block-start: var(--space-4);
		border-block-start: var(--border-width-thin) solid var(--color-border);
	}

	h3 {
		font-size: var(--font-size-md);
		overflow-wrap: anywhere;
	}

	.hint {
		margin: 0;
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	.start {
		display: flex;
	}

	.outcome {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
	}
</style>
