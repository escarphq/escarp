<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { Snippet } from 'svelte';

	interface Props {
		title?: string;
		width?: 'reading' | 'content';
		children: Snippet;
	}

	let { title, width = 'content', children }: Props = $props();

	const documentTitle = $derived(title ? `${title} · Rhemon` : 'Rhemon');
</script>

<svelte:head>
	<title>{documentTitle}</title>
</svelte:head>

<div class={['page', width]}>
	{@render children()}
</div>

<style>
	.page {
		inline-size: 100%;
		margin-inline: auto;
		padding-block: var(--space-6) var(--space-8);
		padding-inline: var(--space-5);
	}

	.content {
		max-inline-size: var(--width-content);
	}

	.reading {
		max-inline-size: calc(var(--measure-reading) + 2 * var(--space-5));
	}

	@media (width < 48rem) {
		.page {
			padding-block: var(--space-5) var(--space-7);
			padding-inline: var(--space-4);
		}
	}
</style>
