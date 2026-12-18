<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import ImageCreditText from './ImageCreditText.svelte';
	import type { ArticleImage } from './types.ts';

	interface Props {
		image: ArticleImage;
		priority?: boolean;
		showCredit?: boolean;
	}

	let { image, priority = false, showCredit = true }: Props = $props();
</script>

<figure class="article-figure">
	<img
		src={image.src}
		alt={image.alt}
		width={image.width}
		height={image.height}
		loading={priority ? 'eager' : 'lazy'}
		fetchpriority={priority ? 'high' : 'auto'}
		decoding="async"
	/>
	{#if showCredit}
		<figcaption><ImageCreditText credit={image.credit} /></figcaption>
	{/if}
</figure>

<style>
	.article-figure {
		display: grid;
		gap: var(--space-2);
	}

	img {
		inline-size: 100%;
		block-size: auto;
		aspect-ratio: var(--article-figure-ratio, 3 / 2);
		object-fit: cover;
		background-color: var(--color-surface-muted);
	}

	figcaption {
		justify-self: end;
		color: var(--color-text-muted);
		font-size: var(--font-size-xs);
	}

	figcaption :global(a) {
		color: inherit;
		text-decoration-color: var(--color-border);
	}

	figcaption :global(a:hover) {
		color: var(--color-text);
		text-decoration-color: currentColor;
	}
</style>
