// SPDX-License-Identifier: AGPL-3.0-only

import type { ImageCrop, ImageFit } from './types.ts';

export const MIN_CROP_SIZE = 0.01;

const SHARE_PRECISION = 10000;
const FULL_TOLERANCE = 1e-6;

export type CropDirection = -1 | 0 | 1;

export interface CropHandle {
	x: CropDirection;
	y: CropDirection;
}

export interface CropPoint {
	x: number;
	y: number;
}

export interface PixelSize {
	width: number;
	height: number;
}

export const FULL_CROP: ImageCrop = { x: 0, y: 0, width: 1, height: 1 };

function clamp(value: number, min: number, max: number): number {
	return Math.min(Math.max(value, min), max);
}

function roundShare(value: number): number {
	return Math.round(value * SHARE_PRECISION) / SHARE_PRECISION;
}

export function isFullCrop(crop: ImageCrop): boolean {
	return (
		crop.x <= FULL_TOLERANCE &&
		crop.y <= FULL_TOLERANCE &&
		crop.width >= 1 - FULL_TOLERANCE &&
		crop.height >= 1 - FULL_TOLERANCE
	);
}

export function isSameCrop(a: ImageCrop | undefined, b: ImageCrop | undefined): boolean {
	if (a === undefined || b === undefined) return a === b;
	return a.x === b.x && a.y === b.y && a.width === b.width && a.height === b.height;
}

function fitInside(crop: ImageCrop): ImageCrop {
	const width = clamp(crop.width, MIN_CROP_SIZE, 1);
	const height = clamp(crop.height, MIN_CROP_SIZE, 1);
	return {
		...crop,
		x: clamp(crop.x, 0, 1 - width),
		y: clamp(crop.y, 0, 1 - height),
		width,
		height
	};
}

function readShare(value: unknown): number | undefined {
	return typeof value === 'number' && Number.isFinite(value) ? value : undefined;
}

export function resolveImageCrop(value: unknown): ImageCrop | undefined {
	if (typeof value !== 'object' || value === null) return undefined;
	const record = value as Record<string, unknown>;
	const x = readShare(record.x);
	const y = readShare(record.y);
	const width = readShare(record.width);
	const height = readShare(record.height);
	if (x === undefined || y === undefined || width === undefined || height === undefined) {
		return undefined;
	}
	const crop = fitInside({ ...record, x, y, width, height });
	return isFullCrop(crop) ? undefined : crop;
}

export function resolveImageFit(value: unknown): ImageFit {
	return value === 'contain' ? 'contain' : 'cover';
}

export function canonicalizeCrop(crop: ImageCrop): ImageCrop | undefined {
	const width = clamp(roundShare(crop.width), MIN_CROP_SIZE, 1);
	const height = clamp(roundShare(crop.height), MIN_CROP_SIZE, 1);
	const canonical = {
		...crop,
		x: clamp(roundShare(crop.x), 0, roundShare(1 - width)),
		y: clamp(roundShare(crop.y), 0, roundShare(1 - height)),
		width,
		height
	};
	return isFullCrop(canonical) ? undefined : canonical;
}

export function measureCropAspectRatio(crop: ImageCrop, imageRatio: number): number {
	return (crop.width / crop.height) * imageRatio;
}

export function measureCropPixels(crop: ImageCrop, image: PixelSize): PixelSize {
	return {
		width: Math.round(crop.width * image.width),
		height: Math.round(crop.height * image.height)
	};
}

export function measureCropUpscale(
	crop: ImageCrop,
	image: PixelSize,
	box: PixelSize,
	fit: ImageFit
): number {
	const widthScale = box.width / (crop.width * image.width);
	const heightScale = box.height / (crop.height * image.height);
	return fit === 'contain' ? Math.min(widthScale, heightScale) : Math.max(widthScale, heightScale);
}

export function cropForAspectRatio(
	crop: ImageCrop,
	imageRatio: number,
	wantedRatio: number
): ImageCrop {
	const area = crop.width * crop.height;
	const width = Math.sqrt((area * wantedRatio) / imageRatio);
	const height = Math.sqrt((area * imageRatio) / wantedRatio);
	const shrink = Math.min(1 / width, 1 / height, 1);
	const fitted = { width: width * shrink, height: height * shrink };
	const centerX = crop.x + crop.width / 2;
	const centerY = crop.y + crop.height / 2;
	return fitInside({
		...crop,
		x: centerX - fitted.width / 2,
		y: centerY - fitted.height / 2,
		...fitted
	});
}

export function moveCrop(crop: ImageCrop, deltaX: number, deltaY: number): ImageCrop {
	return fitInside({ ...crop, x: crop.x + deltaX, y: crop.y + deltaY });
}

export function zoomCrop(crop: ImageCrop, factor: number, focus: CropPoint): ImageCrop {
	const fewest = Math.max(crop.width, crop.height);
	const most = Math.min(crop.width, crop.height) / MIN_CROP_SIZE;
	const bounded = clamp(factor, fewest, most);
	const width = crop.width / bounded;
	const height = crop.height / bounded;
	const relativeX = clamp((focus.x - crop.x) / crop.width, 0, 1);
	const relativeY = clamp((focus.y - crop.y) / crop.height, 0, 1);
	return fitInside({
		...crop,
		x: focus.x - relativeX * width,
		y: focus.y - relativeY * height,
		width,
		height
	});
}

export function getCropCenter(crop: ImageCrop): CropPoint {
	return { x: crop.x + crop.width / 2, y: crop.y + crop.height / 2 };
}

export function getCropZoom(crop: ImageCrop): number {
	return 1 / Math.max(crop.width, crop.height);
}

export function setCropZoom(crop: ImageCrop, zoom: number): ImageCrop {
	return zoomCrop(crop, zoom / getCropZoom(crop), getCropCenter(crop));
}

export function setCropCenter(crop: ImageCrop, center: CropPoint): ImageCrop {
	return fitInside({
		...crop,
		x: center.x - crop.width / 2,
		y: center.y - crop.height / 2
	});
}

function resizeAxis(
	start: number,
	size: number,
	direction: CropDirection,
	delta: number
): { start: number; size: number } {
	if (direction < 0) {
		const edge = clamp(start + delta, 0, start + size - MIN_CROP_SIZE);
		return { start: edge, size: start + size - edge };
	}
	if (direction > 0) {
		const edge = clamp(start + size + delta, start + MIN_CROP_SIZE, 1);
		return { start, size: edge - start };
	}
	return { start, size };
}

function resizeFree(crop: ImageCrop, handle: CropHandle, delta: CropPoint): ImageCrop {
	const horizontal = resizeAxis(crop.x, crop.width, handle.x, delta.x);
	const vertical = resizeAxis(crop.y, crop.height, handle.y, delta.y);
	return {
		...crop,
		x: horizontal.start,
		y: vertical.start,
		width: horizontal.size,
		height: vertical.size
	};
}

function pickScale(crop: ImageCrop, handle: CropHandle, delta: CropPoint): number {
	const scaleX = handle.x === 0 ? undefined : (crop.width + handle.x * delta.x) / crop.width;
	const scaleY = handle.y === 0 ? undefined : (crop.height + handle.y * delta.y) / crop.height;
	if (scaleX === undefined) return scaleY ?? 1;
	if (scaleY === undefined) return scaleX;
	return Math.abs(scaleX - 1) >= Math.abs(scaleY - 1) ? scaleX : scaleY;
}

function measureRoom(start: number, size: number, direction: CropDirection): number {
	if (direction > 0) return 1 - start;
	if (direction < 0) return start + size;
	return 2 * Math.min(start + size / 2, 1 - start - size / 2);
}

function anchorStart(start: number, size: number, direction: CropDirection, next: number): number {
	if (direction > 0) return start;
	if (direction < 0) return start + size - next;
	return start + size / 2 - next / 2;
}

function resizeLocked(crop: ImageCrop, handle: CropHandle, delta: CropPoint): ImageCrop {
	const smallest = Math.max(MIN_CROP_SIZE / crop.width, MIN_CROP_SIZE / crop.height);
	const largest = Math.min(
		measureRoom(crop.x, crop.width, handle.x) / crop.width,
		measureRoom(crop.y, crop.height, handle.y) / crop.height
	);
	const scale = Math.max(Math.min(pickScale(crop, handle, delta), largest), smallest);
	const width = crop.width * scale;
	const height = crop.height * scale;
	return {
		...crop,
		x: anchorStart(crop.x, crop.width, handle.x, width),
		y: anchorStart(crop.y, crop.height, handle.y, height),
		width,
		height
	};
}

export function resizeCrop(
	crop: ImageCrop,
	handle: CropHandle,
	delta: CropPoint,
	keepAspectRatio: boolean
): ImageCrop {
	return fitInside(
		keepAspectRatio ? resizeLocked(crop, handle, delta) : resizeFree(crop, handle, delta)
	);
}
