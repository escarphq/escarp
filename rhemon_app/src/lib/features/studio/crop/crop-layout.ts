// SPDX-License-Identifier: AGPL-3.0-only

import type { CropPoint } from '#lib/features/documents/image-crop.ts';
import type { ImageCrop, ImageFit } from '#lib/features/documents/types.ts';
import type { Point, Rect } from '../canvas/geometry.ts';

export function placeOriginalImage(
	box: Rect,
	imageRatio: number,
	anchor: ImageCrop,
	fit: ImageFit
): Rect {
	const widthScale = box.width / anchor.width;
	const heightScale = (box.height * imageRatio) / anchor.height;
	const width =
		fit === 'contain' ? Math.min(widthScale, heightScale) : Math.max(widthScale, heightScale);
	const height = width / imageRatio;
	return {
		x: box.x + (box.width - anchor.width * width) / 2 - anchor.x * width,
		y: box.y + (box.height - anchor.height * height) / 2 - anchor.y * height,
		width,
		height
	};
}

export function placeCropWindow(image: Rect, crop: ImageCrop): Rect {
	return {
		x: image.x + crop.x * image.width,
		y: image.y + crop.y * image.height,
		width: crop.width * image.width,
		height: crop.height * image.height
	};
}

export function toCropShares(image: Rect, offset: Point): CropPoint {
	return { x: offset.x / image.width, y: offset.y / image.height };
}

export function toCropPoint(image: Rect, point: Point): CropPoint {
	return toCropShares(image, { x: point.x - image.x, y: point.y - image.y });
}
