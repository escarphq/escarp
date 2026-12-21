<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import { WIZARD_STEPS, type WizardStep } from './steps.ts';

	interface Props {
		current: WizardStep;
	}

	let { current }: Props = $props();

	const position = $derived(WIZARD_STEPS.findIndex(({ step }) => step === current));
</script>

<ol aria-label={m.console_redaction_steps()}>
	{#each WIZARD_STEPS as { step, label }, index (step)}
		<li class={{ passed: index < position }} aria-current={step === current ? 'step' : undefined}>
			<span class="number">{index + 1}</span>
			<span>{label()}</span>
		</li>
	{/each}
</ol>

<style>
	ol {
		display: flex;
		flex-wrap: wrap;
		gap: var(--space-2) var(--space-5);
		margin: 0;
		padding: 0;
		list-style: none;
	}

	li {
		display: flex;
		align-items: center;
		gap: var(--space-2);
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	.number {
		display: grid;
		place-items: center;
		inline-size: var(--space-5);
		block-size: var(--space-5);
		border: var(--border-width-thin) solid var(--color-control-border);
		border-radius: var(--radius-full);
		font-variant-numeric: tabular-nums;
	}

	.passed .number {
		background-color: var(--color-surface-muted);
	}

	[aria-current] {
		color: var(--color-text);
		font-weight: var(--font-weight-semibold);
	}

	[aria-current] .number {
		border-color: var(--color-accent);
		background-color: var(--color-accent);
		color: var(--color-on-accent);
	}

	@media (width < 40rem) {
		li:not([aria-current]) span:last-child {
			position: absolute;
			inline-size: 1px;
			block-size: 1px;
			overflow: hidden;
			clip-path: inset(50%);
			white-space: nowrap;
		}

		ol {
			position: relative;
			gap: var(--space-2);
		}
	}

	@media (forced-colors: active) {
		[aria-current] .number {
			outline: var(--border-width-thick) solid Highlight;
		}
	}
</style>
