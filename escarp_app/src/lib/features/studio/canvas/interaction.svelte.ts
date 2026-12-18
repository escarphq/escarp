// SPDX-License-Identifier: AGPL-3.0-only

import { SvelteMap } from 'svelte/reactivity';
import type { Frame, NodeId } from '#lib/features/documents/types.ts';
import { collectMovableFrames } from './actions.ts';
import type { CanvasEditor } from './canvas-editor.svelte.ts';
import {
	boundingRect,
	containsPoint,
	rectFromPoints,
	rectsIntersect,
	type Point,
	type Rect
} from './geometry.ts';
import { translateFrames } from './transforms.ts';

const PRIMARY_BUTTON = 0;
const MIDDLE_BUTTON = 1;
const DRAG_THRESHOLD = 3;
const WHEEL_ZOOM_SENSITIVITY = 0.002;
const WHEEL_LINE_HEIGHT = 16;

interface PointerSample {
	screen: Point;
	shiftKey: boolean;
	altKey: boolean;
}

interface PanGesture {
	kind: 'pan';
	last: Point;
}

interface MarqueeGesture {
	kind: 'marquee';
	origin: Point;
	baseSelection: readonly NodeId[];
}

interface MoveGesture {
	kind: 'move';
	origin: Point;
	frames: ReadonlyMap<NodeId, Frame>;
	offset: Point | undefined;
}

interface PinchGesture {
	kind: 'pinch';
	distance: number;
	midpoint: Point;
}

type Gesture = PanGesture | MarqueeGesture | MoveGesture | PinchGesture;

function readPoint(event: PointerEvent | WheelEvent, element: HTMLElement): Point {
	const bounds = element.getBoundingClientRect();
	return { x: event.clientX - bounds.left, y: event.clientY - bounds.top };
}

function sampleOf(event: PointerEvent, element: HTMLElement): PointerSample {
	return { screen: readPoint(event, element), shiftKey: event.shiftKey, altKey: event.altKey };
}

function distanceBetween(a: Point, b: Point): number {
	return Math.hypot(a.x - b.x, a.y - b.y);
}

function midpointOf(a: Point, b: Point): Point {
	return { x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 };
}

function wheelDelta(event: WheelEvent): Point {
	const scale = event.deltaMode === WheelEvent.DOM_DELTA_LINE ? WHEEL_LINE_HEIGHT : 1;
	if (event.shiftKey && event.deltaX === 0) return { x: event.deltaY * scale, y: 0 };
	return { x: event.deltaX * scale, y: event.deltaY * scale };
}

export class CanvasInteraction {
	readonly #editor: CanvasEditor;
	#gesture: Gesture | undefined;
	#pointerId: number | undefined;
	#pending: PointerSample | undefined;
	#frameRequest = 0;
	readonly #touches = new SvelteMap<number, Point>();

	marquee = $state.raw<Rect | undefined>(undefined);
	spacePressed = $state(false);
	panning = $state(false);

	constructor(editor: CanvasEditor) {
		this.#editor = editor;
	}

	hitTest(screen: Point): NodeId | undefined {
		const editor = this.#editor;
		const design = editor.toDesign(screen);
		return editor.hitOrder.find((id) => {
			const box = editor.boxes.get(id);
			return box !== undefined && editor.can(id, 'select') && containsPoint(box, design);
		});
	}

	pointerDown(event: PointerEvent, element: HTMLElement) {
		const point = readPoint(event, element);
		if (event.pointerType === 'touch') this.#touches.set(event.pointerId, point);
		if (this.#touches.size === 2) {
			this.cancel();
			this.#startPinch();
			return;
		}
		if (this.#gesture) return;
		const panRequested =
			event.button === MIDDLE_BUTTON || (event.button === PRIMARY_BUTTON && this.spacePressed);
		if (panRequested) {
			this.#start(event, element, { kind: 'pan', last: point });
			this.panning = true;
			return;
		}
		if (event.button !== PRIMARY_BUTTON || this.#editor.readerPreview) return;
		const hit = this.hitTest(point);
		const gesture =
			hit === undefined
				? this.#startMarquee(point, event.shiftKey)
				: this.#select(hit, point, event.shiftKey);
		if (gesture) this.#start(event, element, gesture);
	}

	pointerMove(event: PointerEvent, element: HTMLElement) {
		const point = readPoint(event, element);
		if (this.#touches.has(event.pointerId)) this.#touches.set(event.pointerId, point);
		if (this.#gesture?.kind === 'pinch') {
			this.#schedule({ screen: point, shiftKey: false, altKey: false });
			return;
		}
		if (!this.#gesture) {
			this.#editor.hoveredId = this.#editor.readerPreview ? undefined : this.hitTest(point);
			return;
		}
		if (event.pointerId !== this.#pointerId) return;
		this.#schedule(sampleOf(event, element));
	}

	pointerUp(event: PointerEvent, element: HTMLElement) {
		this.#touches.delete(event.pointerId);
		if (this.#gesture?.kind === 'pinch') {
			if (this.#touches.size < 2) this.#reset();
			return;
		}
		if (event.pointerId !== this.#pointerId || !this.#gesture) return;
		this.#apply(sampleOf(event, element));
		this.#finish();
		this.#reset();
	}

	pointerCancel(event: PointerEvent) {
		this.#touches.delete(event.pointerId);
		if (event.pointerId === this.#pointerId || this.#gesture?.kind === 'pinch') this.cancel();
	}

	pointerLeave() {
		if (!this.#gesture) this.#editor.hoveredId = undefined;
	}

	cancel(): boolean {
		if (!this.#gesture) return false;
		this.#editor.store.cancelPreview();
		if (this.#gesture.kind === 'marquee')
			this.#editor.selection.replace(this.#gesture.baseSelection);
		this.#reset();
		return true;
	}

	wheel(event: WheelEvent, element: HTMLElement) {
		event.preventDefault();
		const viewport = this.#editor.viewport;
		const delta = wheelDelta(event);
		if (event.ctrlKey || event.metaKey) {
			viewport.zoomAt(
				readPoint(event, element),
				viewport.zoom * Math.exp(-delta.y * WHEEL_ZOOM_SENSITIVITY)
			);
			return;
		}
		viewport.panBy(-delta.x, -delta.y);
	}

	#start(event: PointerEvent, element: HTMLElement, gesture: Gesture) {
		event.preventDefault();
		element.setPointerCapture(event.pointerId);
		this.#gesture = gesture;
		this.#pointerId = event.pointerId;
	}

	#select(hit: NodeId, point: Point, additive: boolean): Gesture | undefined {
		const { selection } = this.#editor;
		if (additive) selection.toggle(hit);
		else if (!selection.has(hit)) selection.replace([hit]);
		if (!selection.has(hit)) return undefined;
		const frames = collectMovableFrames(this.#editor);
		if (frames.size === 0) return undefined;
		return { kind: 'move', origin: point, frames, offset: undefined };
	}

	#startMarquee(point: Point, additive: boolean): Gesture {
		const baseSelection = additive ? this.#editor.selection.ids : [];
		this.#editor.selection.replace(baseSelection);
		return { kind: 'marquee', origin: point, baseSelection };
	}

	#startPinch() {
		const [first, second] = [...this.#touches.values()];
		this.#gesture = {
			kind: 'pinch',
			distance: distanceBetween(first, second),
			midpoint: midpointOf(first, second)
		};
	}

	#schedule(sample: PointerSample) {
		this.#pending = sample;
		if (this.#frameRequest !== 0) return;
		this.#frameRequest = requestAnimationFrame(() => {
			this.#frameRequest = 0;
			const pending = this.#pending;
			this.#pending = undefined;
			if (pending) this.#apply(pending);
		});
	}

	#apply(sample: PointerSample) {
		const gesture = this.#gesture;
		switch (gesture?.kind) {
			case 'pan':
				this.#editor.viewport.panBy(
					sample.screen.x - gesture.last.x,
					sample.screen.y - gesture.last.y
				);
				gesture.last = sample.screen;
				return;
			case 'pinch':
				return this.#applyPinch(gesture);
			case 'marquee':
				return this.#applyMarquee(gesture, sample);
			case 'move':
				return this.#applyMove(gesture, sample);
		}
	}

	#applyPinch(gesture: PinchGesture) {
		const [first, second] = [...this.#touches.values()];
		if (!first || !second) return;
		const distance = distanceBetween(first, second);
		const midpoint = midpointOf(first, second);
		const viewport = this.#editor.viewport;
		viewport.panBy(midpoint.x - gesture.midpoint.x, midpoint.y - gesture.midpoint.y);
		viewport.zoomAt(midpoint, viewport.zoom * (distance / gesture.distance));
		gesture.distance = distance;
		gesture.midpoint = midpoint;
	}

	#applyMarquee(gesture: MarqueeGesture, sample: PointerSample) {
		const editor = this.#editor;
		const marquee = rectFromPoints([gesture.origin, sample.screen]);
		this.marquee = marquee;
		const area = rectFromPoints([editor.toDesign(gesture.origin), editor.toDesign(sample.screen)]);
		const enclosed = editor.hitOrder.filter((id) => {
			const box = editor.boxes.get(id);
			return (
				box !== undefined && editor.can(id, 'select') && rectsIntersect(boundingRect(box), area)
			);
		});
		editor.selection.replace([...gesture.baseSelection, ...enclosed]);
	}

	#applyMove(gesture: MoveGesture, sample: PointerSample) {
		const editor = this.#editor;
		const screenDelta = {
			x: sample.screen.x - gesture.origin.x,
			y: sample.screen.y - gesture.origin.y
		};
		if (!gesture.offset && Math.hypot(screenDelta.x, screenDelta.y) < DRAG_THRESHOLD) return;
		const offset = { x: screenDelta.x / editor.screenScale, y: screenDelta.y / editor.screenScale };
		if (sample.shiftKey) {
			if (Math.abs(offset.x) >= Math.abs(offset.y)) offset.y = 0;
			else offset.x = 0;
		}
		gesture.offset = offset;
		editor.store.preview(this.#moveTransaction(gesture.frames, offset));
	}

	#moveTransaction(frames: ReadonlyMap<NodeId, Frame>, offset: Point) {
		return { label: 'Move', operations: translateFrames(frames, this.#editor.breakpoint, offset) };
	}

	#finish() {
		const gesture = this.#gesture;
		if (gesture?.kind === 'move' && gesture.offset) {
			this.#editor.store.commit(this.#moveTransaction(gesture.frames, gesture.offset));
		}
	}

	#reset() {
		if (this.#frameRequest !== 0) cancelAnimationFrame(this.#frameRequest);
		this.#frameRequest = 0;
		this.#pending = undefined;
		this.#gesture = undefined;
		this.#pointerId = undefined;
		this.marquee = undefined;
		this.panning = false;
	}
}
