<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';

	interface Props {
		checked: boolean;
		error?: string;
	}

	let { checked = $bindable(), error }: Props = $props();

	const id = $props.id();
	const hintId = `${id}-hint`;
	const errorId = `${id}-error`;
</script>

<div class={['consent', { invalid: Boolean(error) }]}>
	<label>
		<input
			bind:checked
			type="checkbox"
			name="bot_rules"
			required
			aria-describedby={error ? `${errorId} ${hintId}` : hintId}
			aria-invalid={error ? 'true' : undefined}
		/>
		<span>{m.settings_developer_rules_label()}</span>
	</label>
	<p id={hintId} class="hint">{m.settings_developer_rules_hint()}</p>
	{#if error}
		<p id={errorId} class="error"><span class="error-cue">{m.field_error_cue()}</span> {error}</p>
	{/if}
</div>

<style>
	.consent {
		display: grid;
		gap: var(--space-2);
		padding: var(--space-3) var(--space-4);
		border: var(--border-width-thin) solid var(--color-border);
		border-radius: var(--radius-md);
		background-color: var(--color-surface-muted);
	}

	.consent.invalid {
		border-color: var(--color-danger);
	}

	label {
		display: grid;
		grid-template-columns: auto 1fr;
		align-items: start;
		gap: var(--space-2);
		font-weight: var(--font-weight-medium);
		line-height: var(--line-height-normal);
		cursor: pointer;
	}

	input {
		inline-size: var(--size-icon);
		block-size: var(--size-icon);
		margin: 0;
		accent-color: var(--color-accent);
	}

	p {
		margin: 0;
		line-height: var(--line-height-normal);
		overflow-wrap: anywhere;
	}

	.hint {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	.error-cue {
		font-weight: var(--font-weight-semibold);
	}

	.error {
		color: var(--color-danger);
		font-size: var(--font-size-sm);
	}
</style>
