<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { MediaCondition } from '../media-state.ts';

	interface Props {
		condition: MediaCondition;
	}

	let { condition }: Props = $props();
</script>

<span class={['status', condition.tone]}>{condition.label}</span>

<style>
	.status {
		--status-color: var(--studio-text-subtle);

		display: flex;
		align-items: center;
		gap: var(--studio-gap-2);
		color: var(--studio-text-subtle);
		font-size: var(--studio-font-size-sm);
	}

	.status::before {
		content: '';
		flex: none;
		inline-size: var(--studio-gap-3);
		block-size: var(--studio-gap-3);
		border-radius: var(--radius-full);
		background-color: var(--status-color);
	}

	.progress {
		--status-color: var(--studio-info);
	}

	.ready {
		--status-color: var(--studio-warning);
	}

	.public {
		--status-color: var(--studio-success);
	}

	.danger {
		--status-color: var(--studio-danger);

		color: var(--studio-danger);
	}
</style>
