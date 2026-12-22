<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { Snippet } from 'svelte';
	import { measureCropAspectRatio } from '#lib/features/documents/image-crop.ts';
	import type { ImageCrop } from '#lib/features/documents/types.ts';

	interface Props {
		crop: ImageCrop;
		mediaRatio: number;
		contain: boolean;
		mediaWidth?: number;
		boxRatio?: number;
		children: Snippet;
	}

	let { crop, mediaRatio, contain, mediaWidth, boxRatio, children }: Props = $props();
</script>

<div
	class={['image-box', { contain }]}
	style:--media-width={mediaWidth === undefined ? undefined : `${mediaWidth}px`}
	style:--media-ratio={mediaRatio}
	style:--box-ratio={boxRatio ?? measureCropAspectRatio(crop, mediaRatio)}
	style:--crop-x={crop.x}
	style:--crop-y={crop.y}
	style:--crop-width={crop.width}
	style:--crop-height={crop.height}
>
	{@render children()}
</div>

<style>
	.image-box {
		--image-width: max(
			100cqw / var(--crop-width),
			100cqh * var(--media-ratio) / var(--crop-height)
		);

		position: relative;
		container-type: size;
		overflow: hidden;
		inline-size: 100%;
		max-inline-size: calc(var(--media-width) * var(--crop-width));
		aspect-ratio: var(--box-ratio);
		background-color: var(--color-surface-muted);
	}

	.image-box.contain {
		--image-width: min(
			100cqw / var(--crop-width),
			100cqh * var(--media-ratio) / var(--crop-height)
		);
	}

	.image-box :global(.cropped-image) {
		position: absolute;
		left: calc(
			(100cqw - var(--crop-width) * var(--image-width)) / 2 - var(--crop-x) * var(--image-width)
		);
		top: calc(
			(100cqh - var(--crop-height) * var(--image-width) / var(--media-ratio)) / 2 - var(--crop-y) *
				var(--image-width) / var(--media-ratio)
		);
		inline-size: var(--image-width);
		block-size: calc(var(--image-width) / var(--media-ratio));
		max-inline-size: none;
	}

	.image-box.contain :global(.cropped-image) {
		clip-path: inset(
			calc(100% * var(--crop-y)) calc(100% * (1 - var(--crop-x) - var(--crop-width)))
				calc(100% * (1 - var(--crop-y) - var(--crop-height))) calc(100% * var(--crop-x))
		);
	}
</style>
