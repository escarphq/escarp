<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import ImageCreditText from '#lib/features/articles/ImageCreditText.svelte';
	import type { ArticleSummary } from '#lib/features/articles/types.ts';
	import HomeSection from './HomeSection.svelte';

	interface Props {
		articles: ArticleSummary[];
	}

	let { articles }: Props = $props();

	const images = $derived(articles.flatMap((article) => article.image ?? []));
</script>

<HomeSection id="featured" title="Featured articles">
	{#if articles.length > 0}
		<ul class="featured">
			{#each articles as article (article.slug)}
				<li>
					{#if article.image}
						<img
							src={article.image.src}
							alt={article.image.alt}
							width={article.image.width}
							height={article.image.height}
							loading="lazy"
							decoding="async"
						/>
					{/if}
					<div class="text">
						<a href={resolve('/articles/[slug]', { slug: article.slug })}>{article.title}</a>
						<p class="description">{article.description}</p>
					</div>
				</li>
			{/each}
		</ul>
		{#if images.length > 0}
			<p class="image-credits">
				<span>Images:</span>
				{#each images as image (image.src)}
					<span class="credit"><ImageCreditText credit={image.credit} /></span>
				{/each}
			</p>
		{/if}
	{:else}
		<p class="empty">No featured articles yet.</p>
	{/if}
</HomeSection>

<style>
	.featured {
		padding: 0;
		list-style: none;
	}

	li {
		display: flex;
		gap: var(--space-3);
		padding-block: var(--space-3);
		border-block-end: var(--border-width-thin) solid var(--color-border);
	}

	img {
		flex: none;
		inline-size: var(--size-thumbnail);
		block-size: var(--size-thumbnail);
		object-fit: cover;
		background-color: var(--color-surface-muted);
	}

	.text {
		display: grid;
		align-content: center;
		gap: var(--space-1);
		min-inline-size: 0;
	}

	a {
		color: var(--color-text);
		font-weight: var(--font-weight-medium);
		text-decoration: none;
	}

	a:hover {
		color: var(--color-accent);
		text-decoration: underline;
	}

	.description {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	.image-credits {
		display: flex;
		flex-wrap: wrap;
		gap: 0 var(--space-2);
		color: var(--color-text-muted);
		font-size: var(--font-size-xs);
	}

	.credit:not(:last-child)::after {
		content: ';';
	}

	.image-credits :global(a) {
		color: inherit;
		font-weight: var(--font-weight-regular);
		text-decoration: underline;
		text-decoration-color: var(--color-border);
	}

	.image-credits :global(a:hover) {
		color: var(--color-text);
		text-decoration-color: currentColor;
	}

	.empty {
		color: var(--color-text-muted);
	}
</style>
