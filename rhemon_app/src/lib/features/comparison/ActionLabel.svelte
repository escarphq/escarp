<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { Change } from './api.ts';
	import { describeAction } from './labels.ts';

	interface Props {
		change: Change;
	}

	let { change }: Props = $props();
</script>

<span class={['action', change.action]}>{describeAction(change)}</span>

<style>
	.action {
		color: var(--color-text-muted);
		font-size: var(--font-size-meta);
		font-weight: var(--font-weight-regular);
	}

	.added {
		color: var(--color-success);
	}

	.removed {
		color: var(--color-danger);
	}
</style>
