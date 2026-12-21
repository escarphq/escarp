<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { CircleCheck, Clock } from '@lucide/svelte';
	import { m } from '#lib/paraglide/messages.js';
	import type { RegisterStatus } from './api.ts';

	interface Props {
		status: RegisterStatus;
		explained?: boolean;
	}

	let { status, explained = true }: Props = $props();

	const Icon = $derived(status === 'written' ? CircleCheck : Clock);
</script>

<div class={['register', status]}>
	<p class="status">
		<Icon aria-hidden="true" />
		{status === 'written'
			? m.console_redaction_register_written()
			: m.console_redaction_register_pending()}
	</p>
	{#if explained}
		<p class="explanation">
			{status === 'written'
				? m.console_redaction_register_written_text()
				: m.console_redaction_register_pending_text()}
		</p>
	{/if}
</div>

<style>
	.register {
		display: grid;
		gap: var(--space-1);
	}

	.status {
		display: inline-flex;
		align-items: center;
		gap: var(--space-1);
		font-size: var(--font-size-sm);
		font-weight: var(--font-weight-medium);
	}

	.status :global(svg) {
		flex: none;
		inline-size: var(--size-icon);
		block-size: var(--size-icon);
	}

	.written .status {
		color: var(--color-success);
	}

	.pending .status {
		color: var(--color-warning);
	}

	.explanation {
		max-inline-size: var(--measure-reading);
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}
</style>
