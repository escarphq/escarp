<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { Snippet } from 'svelte';

	interface Props {
		title: string;
		description: string;
		children: Snippet;
	}

	let { title, description, children }: Props = $props();
</script>

<div class="preference">
	<div class="text">
		<p class="title">{title}</p>
		<p class="description">{description}</p>
	</div>
	<div class="control">{@render children()}</div>
</div>

<style>
	.preference {
		display: grid;
		gap: var(--space-3);
		padding-block: var(--space-3);
		border-block-start: var(--border-width-thin) solid var(--color-border);
	}

	.text {
		display: grid;
		gap: var(--space-1);
	}

	.title {
		font-weight: var(--font-weight-medium);
	}

	.description {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	@media (width >= 40rem) {
		.preference {
			grid-template-columns: minmax(0, 1fr) auto;
			align-items: center;
			gap: var(--space-5);
		}
	}
</style>
