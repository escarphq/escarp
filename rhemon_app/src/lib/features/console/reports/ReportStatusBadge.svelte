<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { describeStatus } from './labels.ts';
	import type { ReportStatus } from './types.ts';

	interface Props {
		status: ReportStatus;
	}

	let { status }: Props = $props();
</script>

<span class={['badge', status]}>{describeStatus(status)}</span>

<style>
	.badge {
		display: inline-block;
		padding: var(--space-1) var(--space-2);
		border: var(--border-width-thin) solid var(--color-control-border);
		border-radius: var(--radius-md);
		font-size: var(--font-size-sm);
		font-weight: var(--font-weight-medium);
		line-height: var(--line-height-tight);
		white-space: nowrap;
	}

	.received {
		border-color: var(--color-warning);
		color: var(--color-warning);
	}

	.closed {
		border-color: var(--color-border);
		color: var(--color-text-muted);
	}

	.decided {
		border-color: var(--color-success);
		color: var(--color-success);
	}

	.acknowledged,
	.in_review {
		border-color: var(--color-accent);
		color: var(--color-accent);
	}
</style>
