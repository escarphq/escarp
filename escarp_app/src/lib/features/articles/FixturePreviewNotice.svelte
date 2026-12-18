<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { FlaskConical } from '@lucide/svelte';
	import type { Snippet } from 'svelte';

	interface Props {
		children: Snippet;
	}

	let { children }: Props = $props();
</script>

<p class="fixture-preview-notice" role="note">
	<FlaskConical class="icon" aria-hidden="true" />
	<span><strong>Development preview.</strong> {@render children()}</span>
</p>

<style>
	.fixture-preview-notice {
		display: flex;
		align-items: flex-start;
		gap: var(--space-2);
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	.fixture-preview-notice :global(.icon) {
		flex: none;
		inline-size: var(--size-icon);
		block-size: var(--size-icon);
		margin-block-start: calc((1lh - var(--size-icon)) / 2);
		color: var(--color-warning);
	}

	strong {
		color: var(--color-text);
		font-weight: var(--font-weight-semibold);
	}
</style>
