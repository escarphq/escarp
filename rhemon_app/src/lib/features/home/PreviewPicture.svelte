<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { ArticleListImage } from '#lib/features/articles/api.ts';
	import CropBox from '#lib/features/reader/CropBox.svelte';
	import { measureDrawnScale } from '#lib/features/reader/media-sizes.ts';
	import { PREVIEW_ASPECT_RATIO, formatSizes, type SizeRule } from './picture-sizes.ts';

	interface Props {
		image: ArticleListImage;
		sizes: readonly SizeRule[];
		priority?: boolean;
		onfail: () => void;
	}

	let { image, sizes, priority = false, onfail }: Props = $props();

	const srcset = $derived(
		image.media.sources?.map((source) => `${source.url} ${source.width}w`).join(', ') || undefined
	);
	const mediaRatio = $derived(image.media.width / image.media.height);
	const framed = $derived(image.crop !== undefined || image.fit === 'contain');
	const drawnScale = $derived(
		framed
			? measureDrawnScale(
					{ crop: image.crop, fit: image.fit, ratio: mediaRatio },
					PREVIEW_ASPECT_RATIO
				)
			: 1
	);
</script>

{#snippet picture(className: string)}
	<img
		class={className}
		loading={priority ? 'eager' : 'lazy'}
		fetchpriority={priority ? 'high' : 'auto'}
		decoding="async"
		{srcset}
		sizes={srcset ? formatSizes(sizes, drawnScale) : undefined}
		src={image.media.src}
		alt={image.alt}
		width={image.media.width}
		height={image.media.height}
		onerror={onfail}
	/>
{/snippet}

{#if framed}
	<div class="frame">
		<CropBox
			crop={image.crop ?? { x: 0, y: 0, width: 1, height: 1 }}
			{mediaRatio}
			contain={image.fit === 'contain'}
			boxRatio={PREVIEW_ASPECT_RATIO}
		>
			{@render picture('cropped-image')}
		</CropBox>
	</div>
{:else}
	{@render picture('preview-picture')}
{/if}

<style>
	.frame,
	.preview-picture {
		border-radius: var(--radius-lg);
	}

	.frame {
		overflow: hidden;
	}

	.preview-picture {
		display: block;
		inline-size: 100%;
		block-size: auto;
		aspect-ratio: 3 / 2;
		object-fit: cover;
		background-color: var(--color-surface-muted);
	}
</style>
