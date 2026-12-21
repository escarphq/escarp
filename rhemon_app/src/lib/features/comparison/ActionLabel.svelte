<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import ArrowUpDown from '@lucide/svelte/icons/arrow-up-down';
	import Minus from '@lucide/svelte/icons/minus';
	import PencilLine from '@lucide/svelte/icons/pencil-line';
	import Plus from '@lucide/svelte/icons/plus';
	import type { Change } from './api.ts';
	import { describeAction } from './labels.ts';

	interface Props {
		change: Change;
	}

	let { change }: Props = $props();

	const ACTION_ICONS = {
		added: Plus,
		removed: Minus,
		changed: PencilLine,
		moved: ArrowUpDown
	};

	const Icon = $derived(ACTION_ICONS[change.action]);
</script>

<span class={['action', change.action]}>
	<Icon class="action-icon" aria-hidden="true" />{describeAction(change)}
</span>

<style>
	.action {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
		font-weight: var(--font-weight-medium);
	}

	.added {
		color: var(--color-success);
	}

	.removed {
		color: var(--color-danger);
	}

	.action :global(.action-icon) {
		display: inline-block;
		inline-size: 1em;
		block-size: 1em;
		margin-inline-end: var(--space-1);
		vertical-align: -0.125em;
	}
</style>
