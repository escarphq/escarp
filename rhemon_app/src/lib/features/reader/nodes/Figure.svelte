<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import ImageOff from '@lucide/svelte/icons/image-off';
	import ImageCreditText from '#lib/features/articles/ImageCreditText.svelte';
	import { hasInlineContent } from '#lib/features/documents/content.ts';
	import {
		FULL_CROP,
		resolveImageCrop,
		resolveImageFit
	} from '#lib/features/documents/image-crop.ts';
	import type { FigureNode } from '#lib/features/documents/types.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { getLocale, getTextDirection } from '#lib/paraglide/runtime.js';
	import { findFrameLayouts, type NodeProps } from '../context.ts';
	import CropBox from '../CropBox.svelte';
	import Frame from '../Frame.svelte';
	import InlineContent from '../InlineContent.svelte';
	import type { MediaProblem, ResolvedMedia } from '../media.ts';
	import { CLASSIC_FIGURE_SIZES, formatFigureSizes } from '../media-sizes.ts';

	let { id, node, context }: NodeProps<FigureNode> = $props();

	const PROBLEM_MESSAGES: Readonly<Record<MediaProblem, () => string>> = {
		removed: m.reader_image_removed,
		missing: m.reader_image_missing,
		unavailable: m.reader_image_unavailable,
		loading: m.reader_image_loading,
		processing: m.reader_image_processing,
		failed: m.reader_image_failed
	};

	let failed = $state.raw<ResolvedMedia>();

	const layouts = $derived(findFrameLayouts(context, id));
	const assetId = $derived(typeof node.media === 'string' ? node.media : undefined);
	const resolved = $derived(assetId === undefined ? undefined : context.resolveMedia(assetId));
	const media = $derived(resolved === failed ? undefined : resolved);
	const problem = $derived<MediaProblem>(
		resolved
			? 'unavailable'
			: assetId === undefined
				? 'missing'
				: (context.describeMediaProblem(assetId) ?? 'missing')
	);
	const srcset = $derived(
		media?.sources?.map((source) => `${source.url} ${source.width}w`).join(', ') || undefined
	);
	const crop = $derived(resolveImageCrop(node.crop));
	const fit = $derived(resolveImageFit(node.fit));
	const mediaRatio = $derived(
		media && media.width > 0 && media.height > 0 ? media.width / media.height : undefined
	);
	const framing = $derived(
		mediaRatio !== undefined && (crop !== undefined || fit === 'contain')
			? { crop: crop ?? FULL_CROP, ratio: mediaRatio }
			: undefined
	);
	const figureSizes = $derived(
		context.edition === 'classic'
			? CLASSIC_FIGURE_SIZES
			: formatFigureSizes(node.frames, layouts, { crop, fit, ratio: mediaRatio ?? 1 })
	);
	const sizes = $derived(srcset ? figureSizes : undefined);
	const alt = $derived(node.decorative === true || typeof node.alt !== 'string' ? '' : node.alt);
	const hasCaption = $derived(hasInlineContent(node.caption));
	const priority = $derived(context.priorityFigureId === id);

	function markFailed(source: ResolvedMedia) {
		failed = source;
	}
</script>

{#snippet image(source: ResolvedMedia, className?: string)}
	<img
		class={className}
		loading={priority ? 'eager' : 'lazy'}
		fetchpriority={priority ? 'high' : 'auto'}
		decoding="async"
		{srcset}
		{sizes}
		src={source.src}
		{alt}
		width={source.width}
		height={source.height}
		style:--media-width={className ? undefined : `${source.width}px`}
		onerror={() => markFailed(source)}
	/>
{/snippet}

<Frame {id} {node} {context} kind="aside">
	<figure class="figure">
		{#if media}
			{@const source = media}
			{#if framing}
				<CropBox
					crop={framing.crop}
					mediaRatio={framing.ratio}
					contain={fit === 'contain'}
					mediaWidth={media.width}
				>
					{@render image(source, 'cropped-image')}
				</CropBox>
			{:else}
				{@render image(source)}
			{/if}
		{:else}
			<div class="unavailable" data-media-problem={problem}>
				<ImageOff class="unavailable-icon" aria-hidden="true" />
				<p lang={getLocale()} dir={getTextDirection()}>{PROBLEM_MESSAGES[problem]()}</p>
				{#if alt}
					<p class="unavailable-alt">{alt}</p>
				{/if}
			</div>
		{/if}
		{#if hasCaption || media?.credit}
			<figcaption>
				{#if hasCaption}
					<span class="caption"><InlineContent content={node.caption} {context} /></span>
				{/if}
				{#if media?.credit}
					<span class="credit" lang={getLocale()} dir={getTextDirection()}>
						<ImageCreditText credit={media.credit} />
					</span>
				{/if}
			</figcaption>
		{/if}
	</figure>
</Frame>

<style>
	.figure {
		display: grid;
		grid-template-rows: minmax(0, 1fr) auto;
		gap: var(--space-2);
	}

	.figure > img {
		inline-size: 100%;
		max-inline-size: var(--media-width);
		block-size: 100%;
		min-block-size: 0;
		object-fit: cover;
		background-color: var(--color-surface-muted);
	}

	.unavailable {
		display: grid;
		place-content: center;
		justify-items: center;
		gap: var(--space-1);
		min-block-size: var(--size-thumbnail);
		padding: var(--space-4);
		border: var(--border-width-thin) dashed var(--color-border);
		border-radius: var(--radius-md);
		background-color: var(--color-surface-muted);
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
		text-align: center;
	}

	.unavailable :global(.unavailable-icon) {
		inline-size: var(--size-icon-lg);
		block-size: var(--size-icon-lg);
	}

	.unavailable-alt {
		color: var(--color-text);
		font-size: var(--font-size-xs);
	}

	figcaption {
		display: grid;
		gap: var(--space-1);
		font-size: max(var(--font-size-xs), calc(var(--font-size-sm) * var(--canvas-scale, 1)));
		line-height: var(--line-height-snug);
	}

	.credit {
		justify-self: end;
		color: var(--color-text-muted);
		font-size: var(--font-size-xs);
	}

	.credit :global(a) {
		color: inherit;
		text-decoration-color: var(--color-border);
	}

	.credit :global(a:hover) {
		color: var(--color-text);
		text-decoration-color: currentColor;
	}
</style>
