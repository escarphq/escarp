// SPDX-License-Identifier: AGPL-3.0-only

import { m } from '#lib/paraglide/messages.js';
import { setNodeField } from '#lib/features/documents/operations.ts';
import {
	canonicalizeCrop,
	cropForAspectRatio,
	FULL_CROP,
	getCropZoom,
	isSameCrop,
	moveCrop,
	resizeCrop,
	resolveImageCrop,
	resolveImageFit,
	setCropZoom,
	zoomCrop,
	type CropHandle
} from '#lib/features/documents/image-crop.ts';
import type { DocumentNode, ImageCrop, ImageFit, NodeId } from '#lib/features/documents/types.ts';
import type { MediaResolver } from '#lib/features/reader/media.ts';
import type { CanvasEditor } from '../canvas/canvas-editor.svelte.ts';
import { boxCenter, rotatePoint, type Point, type Rect } from '../canvas/geometry.ts';
import { NODE_ID_ATTRIBUTE } from '../canvas/measure.ts';
import { placeCropWindow, placeOriginalImage, toCropPoint, toCropShares } from './crop-layout.ts';
import { resolvePresetRatio, type CropPresetId } from './crop-presets.ts';
import { measureImageBox } from './image-box.ts';

const NUDGE_PIXELS = 1;
const NUDGE_LARGE_PIXELS = 10;
const KEY_ZOOM_STEP = 1.1;
const KEY_ZOOM_LARGE_STEP = 1.5;
const WHEEL_ZOOM_SENSITIVITY = 0.002;
const WHEEL_LINE_HEIGHT = 16;

export const MAX_SLIDER_ZOOM = 10;

type CropDrag =
	| { kind: 'move'; origin: Point; start: ImageCrop }
	| { kind: 'resize'; origin: Point; start: ImageCrop; handle: CropHandle };

const KEY_ZOOM_DIRECTIONS: Readonly<Record<string, 1 | -1>> = {
	'+': 1,
	'=': 1,
	'-': -1,
	_: -1
};

const KEY_NUDGES: Readonly<Record<string, Point>> = {
	ArrowLeft: { x: -1, y: 0 },
	ArrowRight: { x: 1, y: 0 },
	ArrowUp: { x: 0, y: -1 },
	ArrowDown: { x: 0, y: 1 }
};

export class ImageCropEditor {
	readonly #editor: CanvasEditor;
	readonly #resolveMedia: MediaResolver;
	readonly #readHost: () => HTMLElement | undefined;
	readonly #onFinish: () => void;
	#drag: CropDrag | undefined;

	id = $state<NodeId | undefined>();
	crop = $state.raw<ImageCrop>(FULL_CROP);
	preset = $state<CropPresetId>('free');
	anchor = $state.raw<ImageCrop>(FULL_CROP);

	readonly node = $derived.by(() =>
		this.id === undefined ? undefined : this.#editor.document.nodes[this.id]
	);
	readonly media = $derived.by(() =>
		typeof this.node?.media === 'string' ? this.#resolveMedia(this.node.media) : undefined
	);
	readonly imageRatio = $derived(
		this.media && this.media.width > 0 && this.media.height > 0
			? this.media.width / this.media.height
			: undefined
	);
	readonly fit: ImageFit = $derived(resolveImageFit(this.node?.fit));
	readonly frame = $derived.by(() =>
		this.id === undefined ? undefined : this.#editor.boxes.get(this.id)
	);
	readonly box: Rect | undefined = $derived.by(() => this.#measureBox());
	readonly image: Rect | undefined = $derived(
		this.box && this.imageRatio
			? placeOriginalImage(this.box, this.imageRatio, this.anchor, this.fit)
			: undefined
	);
	readonly window: Rect | undefined = $derived(
		this.image ? placeCropWindow(this.image, this.crop) : undefined
	);
	readonly center = $derived.by(() =>
		this.frame ? this.#editor.toScreen(boxCenter(this.frame)) : undefined
	);
	readonly zoom = $derived(getCropZoom(this.crop));
	readonly ratioLocked = $derived(this.preset !== 'free');

	constructor(
		editor: CanvasEditor,
		resolveMedia: MediaResolver,
		readHost: () => HTMLElement | undefined,
		onFinish: () => void
	) {
		this.#editor = editor;
		this.#resolveMedia = resolveMedia;
		this.#readHost = readHost;
		this.#onFinish = onFinish;
	}

	get active(): boolean {
		return this.id !== undefined;
	}

	canStart(id: NodeId): boolean {
		const node = this.#editor.document.nodes[id];
		if (node?.type !== 'figure' || typeof node.media !== 'string') return false;
		const media = this.#resolveMedia(node.media);
		return media !== undefined && media.width > 0 && media.height > 0;
	}

	start(id: NodeId) {
		if (!this.canStart(id)) return;
		const crop = resolveImageCrop(this.#editor.document.nodes[id].crop) ?? FULL_CROP;
		this.id = id;
		this.crop = crop;
		this.anchor = crop;
		this.preset = 'free';
		this.#drag = undefined;
	}

	finish(apply: boolean) {
		const { id, node } = this;
		const crop = canonicalizeCrop(this.crop);
		this.id = undefined;
		this.#drag = undefined;
		if (apply && id !== undefined && node?.type === 'figure') this.#commit(id, node, crop);
		this.#onFinish();
	}

	hitsImage(id: NodeId, point: Point): boolean {
		const frame = this.#editor.boxes.get(id);
		const fractions = frame && this.#measureFractions(id, frame.rotation);
		if (!frame || !fractions) return false;
		const center = boxCenter(frame);
		const local = rotatePoint({ x: point.x - center.x, y: point.y - center.y }, -frame.rotation);
		const x = 0.5 + local.x / frame.width;
		const y = 0.5 + local.y / frame.height;
		return (
			x >= fractions.x &&
			x <= fractions.x + fractions.width &&
			y >= fractions.y &&
			y <= fractions.y + fractions.height
		);
	}

	reset() {
		this.crop = FULL_CROP;
		this.preset = 'free';
	}

	setPreset(preset: CropPresetId) {
		this.preset = preset;
		const ratio = this.#readPresetRatio();
		if (ratio !== undefined && this.imageRatio !== undefined) {
			this.crop = cropForAspectRatio(this.crop, this.imageRatio, ratio);
		}
	}

	setZoom(zoom: number) {
		this.crop = setCropZoom(this.crop, zoom);
	}

	startMove(screen: Point) {
		this.#startDrag({ kind: 'move', origin: screen, start: this.crop });
	}

	startResize(handle: CropHandle, screen: Point) {
		this.#startDrag({ kind: 'resize', origin: screen, start: this.crop, handle });
	}

	drag(screen: Point, keepAspectRatio: boolean) {
		const drag = this.#drag;
		const { image } = this;
		if (!drag || !image) return;
		const delta = rotatePoint(
			{ x: screen.x - drag.origin.x, y: screen.y - drag.origin.y },
			-this.#readRotation()
		);
		const shares = toCropShares(image, delta);
		this.crop =
			drag.kind === 'move'
				? moveCrop(drag.start, shares.x, shares.y)
				: resizeCrop(drag.start, drag.handle, shares, keepAspectRatio || this.ratioLocked);
	}

	endDrag() {
		this.#drag = undefined;
	}

	handleWheel(event: WheelEvent, screen: Point): boolean {
		const { image, center } = this;
		if (!image || !center) return false;
		const scale = event.deltaMode === WheelEvent.DOM_DELTA_LINE ? WHEEL_LINE_HEIGHT : 1;
		const local = rotatePoint(
			{ x: screen.x - center.x, y: screen.y - center.y },
			-this.#readRotation()
		);
		const factor = Math.exp(-event.deltaY * scale * WHEEL_ZOOM_SENSITIVITY);
		this.crop = zoomCrop(this.crop, factor, toCropPoint(image, local));
		return true;
	}

	handleKey(event: KeyboardEvent): boolean {
		if (event.key === 'Enter') return this.#end(true);
		if (event.key === 'Escape') return this.#end(false);
		if (event.ctrlKey || event.metaKey || event.altKey) return false;
		const nudge = KEY_NUDGES[event.key];
		if (nudge) return this.#nudge(nudge, event.shiftKey);
		const direction = KEY_ZOOM_DIRECTIONS[event.key];
		if (direction === undefined) return false;
		const step = event.shiftKey ? KEY_ZOOM_LARGE_STEP : KEY_ZOOM_STEP;
		const { x, y, width, height } = this.crop;
		this.crop = zoomCrop(this.crop, step ** direction, {
			x: x + width / 2,
			y: y + height / 2
		});
		return true;
	}

	#commit(id: NodeId, node: DocumentNode, crop: ImageCrop | undefined) {
		if (isSameCrop(crop, resolveImageCrop(node.crop))) return;
		this.#editor.store.commit({
			label: m.studio_history_crop_image(),
			operations: [setNodeField(id, 'crop', crop)]
		});
	}

	#end(apply: boolean): boolean {
		this.finish(apply);
		return true;
	}

	#nudge(direction: Point, large: boolean): boolean {
		const { image } = this;
		if (!image) return false;
		const pixels = large ? NUDGE_LARGE_PIXELS : NUDGE_PIXELS;
		const shares = toCropShares(image, { x: direction.x * pixels, y: direction.y * pixels });
		this.crop = moveCrop(this.crop, shares.x, shares.y);
		return true;
	}

	#startDrag(drag: CropDrag) {
		this.#drag = drag;
	}

	#readRotation(): number {
		return this.frame?.rotation ?? 0;
	}

	#readPresetRatio(): number | undefined {
		const { box, imageRatio } = this;
		if (!box || imageRatio === undefined) return undefined;
		return resolvePresetRatio(this.preset, { image: imageRatio, frame: box.width / box.height });
	}

	#measureFractions(id: NodeId, rotation: number): Rect | undefined {
		const element = this.#readHost()?.querySelector(`[${NODE_ID_ATTRIBUTE}="${CSS.escape(id)}"]`);
		if (!(element instanceof HTMLElement)) return undefined;
		return measureImageBox(element, this.#editor.viewport.zoom, rotation);
	}

	#measureBox(): Rect | undefined {
		const { id, frame } = this;
		const fractions =
			id === undefined || !frame ? undefined : this.#measureFractions(id, frame.rotation);
		if (!frame || !fractions) return undefined;
		const scale = this.#editor.screenScale;
		const width = frame.width * scale;
		const height = frame.height * scale;
		return {
			x: (fractions.x - 0.5) * width,
			y: (fractions.y - 0.5) * height,
			width: fractions.width * width,
			height: fractions.height * height
		};
	}
}
