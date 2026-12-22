<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { ArticleListImage } from '#lib/features/articles/api.ts';
	import { getContentDirection } from '#lib/features/documents/content-language.ts';
	import PreviewCredit from './PreviewCredit.svelte';
	import PreviewMeta from './PreviewMeta.svelte';
	import PreviewPicture from './PreviewPicture.svelte';
	import PreviewTitle from './PreviewTitle.svelte';
	import type { SizeRule } from './picture-sizes.ts';
	import type { ArticlePreview } from './previews.ts';

	interface Props {
		preview: ArticlePreview;
		image: ArticleListImage;
	}

	let { preview, image }: Props = $props();

	const THUMBNAIL_WIDTH = '7rem';
	const GRID_IMAGE_SIZES: readonly SizeRule[] = [
		{ condition: '(min-width: 67rem)', width: '20rem' },
		{ condition: '(min-width: 48rem)', width: '30vw' },
		{ condition: '(min-width: 32rem)', width: '50vw' },
		{ width: THUMBNAIL_WIDTH }
	];

	let failedImage = $state<ArticleListImage>();

	const failed = $derived(image === failedImage);
</script>

<li class={['entry', { failed }]} style:--thumbnail-width={THUMBNAIL_WIDTH}>
	{#if !failed}
		<div class="picture">
			<PreviewPicture {image} sizes={GRID_IMAGE_SIZES} onfail={() => (failedImage = image)} />
		</div>
	{/if}
	<PreviewTitle article={preview.article} />
	{#if preview.excerpt}
		<p
			class="excerpt"
			lang={preview.article.language || undefined}
			dir={getContentDirection(preview.article.language)}
		>
			{preview.excerpt}
		</p>
	{/if}
	<div class="facts">
		<PreviewMeta article={preview.article} />
		{#if !failed && image.media.credit}
			<PreviewCredit credit={image.media.credit} />
		{/if}
	</div>
</li>

<style>
	.entry {
		position: relative;
		display: grid;
		grid-template-columns: minmax(0, 1fr) var(--thumbnail-width);
		grid-template-areas:
			'title picture'
			'excerpt picture'
			'facts facts';
		gap: var(--space-1) var(--space-4);
		align-content: start;
	}

	.failed {
		grid-template-columns: minmax(0, 1fr);
		grid-template-areas: 'title' 'excerpt' 'facts';
	}

	.picture {
		grid-area: picture;
		padding-block-start: var(--space-1);
	}

	.entry > :global(.preview-title) {
		grid-area: title;
	}

	.excerpt {
		grid-area: excerpt;
		display: -webkit-box;
		overflow: hidden;
		-webkit-box-orient: vertical;
		-webkit-line-clamp: 3;
		line-clamp: 3;
		font-family: var(--font-family-reading);
		font-size: var(--font-size-sm);
		line-height: var(--line-height-normal);
		overflow-wrap: break-word;
	}

	.facts {
		grid-area: facts;
		display: grid;
		gap: var(--space-1);
	}

	@container more-previews (width >= 30rem) {
		.entry {
			grid-row: span 4;
			grid-template-columns: minmax(0, 1fr);
			grid-template-rows: subgrid;
			grid-template-areas: 'picture' 'title' 'excerpt' 'facts';
			row-gap: var(--space-2);
		}

		.picture {
			padding-block-start: 0;
		}
	}
</style>
