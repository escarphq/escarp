<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { ResolvedLayouts } from '#lib/features/documents/layout.ts';
	import type { ResolvedBackground } from '#lib/features/documents/node-style.ts';
	import type { Frames } from '#lib/features/documents/types.ts';
	import { findNaturalWidth, formatGradient, formatTileImage } from './box-style.ts';
	import type { RenderContext } from './context.ts';
	import { formatBackgroundSizes } from './media-sizes.ts';

	interface Props {
		paint: ResolvedBackground;
		context: RenderContext;
		frames?: Frames;
		layouts?: ResolvedLayouts;
	}

	let { paint, context, frames, layouts }: Props = $props();

	const image = $derived(paint.image);
	const media = $derived(image && context.resolveMedia(image.media));
	const srcset = $derived(
		media?.sources?.map((source) => `${source.url} ${source.width}w`).join(', ') || undefined
	);
	const imageScale = $derived(image?.fit === 'cover' ? Math.max(image.scale, 1) : image?.scale);
</script>

<div class="paint" aria-hidden="true">
	{#if paint.gradient}
		<div class="paint-gradient" style:--node-gradient={formatGradient(paint.gradient)}></div>
	{/if}
	{#if image && media}
		{#if image.fit === 'tile'}
			<div
				class="paint-tile"
				style:--image-x={image.x}
				style:--image-y={image.y}
				style:--tile-width={findNaturalWidth(media) * image.scale}
				style:--tile-image={formatTileImage(media, image.scale)}
				style:opacity={image.opacity}
			></div>
		{:else}
			<img
				class="paint-image"
				loading="lazy"
				decoding="async"
				{srcset}
				sizes={srcset && formatBackgroundSizes(media, image, frames, layouts)}
				src={media.src}
				alt=""
				style:--image-x={image.x}
				style:--image-y={image.y}
				style:--image-scale={imageScale}
				style:object-fit={image.fit}
				style:opacity={image.opacity}
			/>
		{/if}
	{/if}
</div>
