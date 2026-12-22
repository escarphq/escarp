// SPDX-License-Identifier: AGPL-3.0-only

import { m } from '#lib/paraglide/messages.js';
import { SvelteMap } from 'svelte/reactivity';
import {
	connectorCrossesArea,
	measureConnectorDistance,
	type ConnectorArea
} from '#lib/features/documents/connector-geometry.ts';
import { resolveConnector } from '#lib/features/documents/connectors.ts';
import type { Frame, NodeId } from '#lib/features/documents/types.ts';
import { collectMovableFrames } from './actions.ts';
import type { CanvasEditor } from './canvas-editor.svelte.ts';
import {
	boundingRect,
	boxCenter,
	containsPoint,
	rectFromPoints,
	rectsIntersect,
	unionRects,
	type Box,
	type Point,
	type Rect
} from './geometry.ts';
import {
	collectSnapTargets,
	constrainToAxis,
	resizeFrame,
	rotateFrame,
	snapMoveOffset,
	snapResizedBox,
	type SnapContext
} from './gestures.ts';
import { hitsPath } from '../drawing/path-nodes.ts';
import { frameOperations } from './grouping.ts';
import { RESIZE_HANDLES, resizeBox, type ResizeHandle } from './resize.ts';
import { pickBoxes } from './scope.ts';
import { mergeSnapLines, type Guide, type RulerGuide } from './snapping.ts';
import { collectColumnLines } from './column-grid.ts';
import { translateFrames } from './transforms.ts';

const PRIMARY_BUTTON = 0;
const MIDDLE_BUTTON = 1;
const DRAG_THRESHOLD = 3;
const WHEEL_ZOOM_SENSITIVITY = 0.002;
const WHEEL_LINE_HEIGHT = 16;
const SNAP_DISTANCE = 6;
const GRID_SIZE = 8;
const ROTATION_STEP = 15;
const MIN_FRAME_SIZE = 8;
const LINE_HIT_REACH = 6;

export const HANDLE_ATTRIBUTE = 'data-handle';
export const ROTATION_HANDLE = 'rotate';

export interface PointerSample {
	screen: Point;
	shiftKey: boolean;
	altKey: boolean;
	touch: boolean;
}

export interface PointerTool {
	readonly active: boolean;
	press: (sample: PointerSample) => boolean;
	drag: (samples: readonly PointerSample[]) => void;
	release: () => void;
	cancel: () => void;
	hover: (sample: PointerSample) => void;
}

interface ToolGesture {
	kind: 'tool';
	tool: PointerTool;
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
	bounds: Rect;
	snap: SnapContext;
	offset: Point | undefined;
}

interface ResizeGesture {
	kind: 'resize';
	id: NodeId;
	handle: ResizeHandle;
	origin: Point;
	box: Box;
	frame: Frame;
	snap: SnapContext;
	result: Frame | undefined;
}

interface RotateGesture {
	kind: 'rotate';
	id: NodeId;
	origin: Point;
	center: Point;
	frame: Frame;
	result: Frame | undefined;
}

interface PinchGesture {
	kind: 'pinch';
	distance: number;
	midpoint: Point;
}

type Gesture =
	| PanGesture
	| MarqueeGesture
	| MoveGesture
	| ResizeGesture
	| RotateGesture
	| PinchGesture
	| ToolGesture;

function readPoint(event: PointerEvent | WheelEvent, element: HTMLElement): Point {
	const bounds = element.getBoundingClientRect();
	return { x: event.clientX - bounds.left, y: event.clientY - bounds.top };
}

function sampleOf(event: PointerEvent, element: HTMLElement): PointerSample {
	return {
		screen: readPoint(event, element),
		shiftKey: event.shiftKey,
		altKey: event.altKey,
		touch: event.pointerType === 'touch'
	};
}

function listSamples(event: PointerEvent, element: HTMLElement): PointerSample[] {
	const coalesced = event.getCoalescedEvents?.() ?? [];
	return (coalesced.length > 0 ? coalesced : [event]).map((entry) => sampleOf(entry, element));
}

function readHandle(target: EventTarget | null): string | undefined {
	if (!(target instanceof Element)) return undefined;
	return target.closest(`[${HANDLE_ATTRIBUTE}]`)?.getAttribute(HANDLE_ATTRIBUTE) ?? undefined;
}

function toArea({ x, y, width, height }: Rect): ConnectorArea {
	return { left: x, top: y, right: x + width, bottom: y + height };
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
	readonly #readRulerGuides: () => readonly RulerGuide[];
	#gesture: Gesture | undefined;
	#pointerId: number | undefined;
	#pending: PointerSample | undefined;
	#frameRequest = 0;
	readonly #touches = new SvelteMap<number, Point>();

	marquee = $state.raw<Rect | undefined>(undefined);
	guides = $state.raw<readonly Guide[]>([]);
	spacePressed = $state(false);
	panning = $state(false);
	panTool = $state(false);
	placer: ((design: Point) => void) | undefined = $state.raw();
	pointerTools: readonly PointerTool[] = [];
	pressedTool = false;

	constructor(editor: CanvasEditor, readRulerGuides: () => readonly RulerGuide[]) {
		this.#editor = editor;
		this.#readRulerGuides = readRulerGuides;
	}

	get gesturing(): boolean {
		return this.#gesture !== undefined;
	}

	isPanRequest({ button }: PointerEvent): boolean {
		return (
			button === MIDDLE_BUTTON || (button === PRIMARY_BUTTON && (this.spacePressed || this.panTool))
		);
	}

	hitTest(screen: Point): NodeId | undefined {
		const editor = this.#editor;
		const design = editor.toDesign(screen);
		return editor.hitOrder.find((id) => {
			const box = editor.boxes.get(id);
			if (!box || !editor.can(id, 'select')) return false;
			const node = editor.document.nodes[id];
			const connector = editor.connectors.get(id);
			if (connector) {
				const reach =
					LINE_HIT_REACH / editor.screenScale + (resolveConnector(node)?.stroke.width ?? 0) / 2;
				return measureConnectorDistance(connector, design) <= reach;
			}
			if (node.type === 'path' && !editor.selection.has(id)) {
				return hitsPath(node, box, design, LINE_HIT_REACH / editor.screenScale);
			}
			return containsPoint(box, design);
		});
	}

	pointerDown(event: PointerEvent, element: HTMLElement) {
		const point = readPoint(event, element);
		this.pressedTool = false;
		if (event.pointerType === 'touch') this.#touches.set(event.pointerId, point);
		if (this.#touches.size === 2) {
			this.cancel();
			this.#startPinch();
			return;
		}
		if (this.#gesture) return;
		this.#editor.store.dismissProblems();
		if (this.isPanRequest(event)) {
			this.#start(event, element, { kind: 'pan', last: point });
			this.panning = true;
			return;
		}
		if (event.button !== PRIMARY_BUTTON || this.#editor.readerPreview) return;
		if (this.placer) {
			this.placer(this.#editor.toDesign(point));
			return;
		}
		const sample = sampleOf(event, element);
		const tool = this.pointerTools.find((candidate) => candidate.press(sample));
		if (tool) {
			this.pressedTool = true;
			this.#start(event, element, { kind: 'tool', tool });
			return;
		}
		const handle = readHandle(event.target);
		if (handle !== undefined) {
			const gesture = this.#startHandle(handle, point);
			if (gesture) this.#start(event, element, gesture);
			return;
		}
		this.#editor.leaveScopeAt(point);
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
			this.#schedule(sampleOf(event, element));
			return;
		}
		if (!this.#gesture) {
			const activeTool = this.pointerTools.find((tool) => tool.active);
			if (activeTool) {
				this.#editor.hoveredId = undefined;
				activeTool.hover(sampleOf(event, element));
				return;
			}
			this.#editor.hoveredId = this.#editor.readerPreview ? undefined : this.hitTest(point);
			return;
		}
		if (event.pointerId !== this.#pointerId) return;
		if (this.#gesture.kind === 'tool') {
			this.#gesture.tool.drag(listSamples(event, element));
			return;
		}
		this.#schedule(sampleOf(event, element));
	}

	pointerUp(event: PointerEvent, element: HTMLElement) {
		this.#touches.delete(event.pointerId);
		if (this.#gesture?.kind === 'pinch') {
			if (this.#touches.size < 2) this.#reset();
			return;
		}
		if (event.pointerId !== this.#pointerId || !this.#gesture) return;
		if (this.#gesture.kind === 'tool') {
			const { tool } = this.#gesture;
			try {
				tool.drag([sampleOf(event, element)]);
				tool.release();
			} finally {
				this.#reset();
			}
			return;
		}
		try {
			this.#apply(sampleOf(event, element));
			this.#finish();
		} catch (error) {
			this.#editor.store.cancelPreview();
			throw error;
		} finally {
			this.#reset();
		}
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
		if (this.#gesture.kind === 'tool') this.#gesture.tool.cancel();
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
		const bounds = unionRects(
			[...frames.keys()].flatMap((id) => {
				const box = this.#editor.boxes.get(id);
				return box ? [boundingRect(box)] : [];
			})
		);
		if (!bounds) return undefined;
		const snap = this.#snapContext([...frames.keys()]);
		return { kind: 'move', origin: point, frames, bounds, snap, offset: undefined };
	}

	#startHandle(handleId: string, point: Point): Gesture | undefined {
		const editor = this.#editor;
		const [id] = editor.selectedIds;
		const box = id === undefined ? undefined : editor.boxes.get(id);
		const frame = id === undefined ? undefined : editor.frameOf(id);
		if (editor.selectedIds.length !== 1 || !box || !frame) return undefined;
		if (handleId === ROTATION_HANDLE) {
			if (!editor.can(id, 'rotate')) return undefined;
			const origin = editor.toDesign(point);
			return { kind: 'rotate', id, origin, center: boxCenter(box), frame, result: undefined };
		}
		const handle = RESIZE_HANDLES.find((candidate) => candidate.id === handleId);
		if (!handle || !editor.can(id, 'resize')) return undefined;
		const snap = this.#snapContext([id]);
		return { kind: 'resize', id, handle, origin: point, box, frame, snap, result: undefined };
	}

	#snapContext(moving: readonly NodeId[]): SnapContext {
		const editor = this.#editor;
		const targets = pickBoxes(editor.boxes, editor.members);
		const ignored = [...moving, ...editor.connectors.keys()];
		const rulerGuides = editor.scoped ? [] : this.#readRulerGuides();
		const lines = collectSnapTargets(targets, ignored, editor.canvasArea, rulerGuides);
		const columns =
			editor.columnGridVisible && editor.canvasArea
				? collectColumnLines(editor.columns, editor.canvasArea)
				: undefined;
		return {
			lines: columns ? mergeSnapLines(lines, columns) : lines,
			threshold: SNAP_DISTANCE / editor.screenScale,
			gridSize: editor.gridSnapping ? GRID_SIZE : undefined
		};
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
			if (!pending) return;
			try {
				this.#apply(pending);
			} catch (error) {
				this.cancel();
				throw error;
			}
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
			case 'resize':
				return this.#applyResize(gesture, sample);
			case 'rotate':
				return this.#applyRotate(gesture, sample);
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
			if (!box || !editor.can(id, 'select') || !rectsIntersect(boundingRect(box), area)) {
				return false;
			}
			const connector = editor.connectors.get(id);
			return !connector || connectorCrossesArea(connector, toArea(area));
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
		const pointerOffset = {
			x: screenDelta.x / editor.screenScale,
			y: screenDelta.y / editor.screenScale
		};
		const constrained = sample.shiftKey ? constrainToAxis(pointerOffset) : pointerOffset;
		const snapped = snapMoveOffset(gesture.bounds, constrained, gesture.snap);
		const offset = {
			x: sample.shiftKey && constrained.x === 0 ? 0 : snapped.offset.x,
			y: sample.shiftKey && constrained.y === 0 ? 0 : snapped.offset.y
		};
		const reached = this.#previewMove(gesture, offset);
		if (!reached) return;
		gesture.offset = reached;
		this.guides = snapped.guides.filter(
			(guide) =>
				reached[guide.axis] === offset[guide.axis] &&
				(!sample.shiftKey || reached[guide.axis] !== 0)
		);
	}

	#previewMove(gesture: MoveGesture, offset: Point): Point | undefined {
		const { store } = this.#editor;
		if (store.preview(this.#moveTransaction(gesture.frames, offset))) return offset;
		const reachable = { x: offset.x, y: Math.min(offset.y, gesture.offset?.y ?? 0) };
		const moved = store.previewInstead(this.#moveTransaction(gesture.frames, reachable));
		return moved ? reachable : undefined;
	}

	#applyResize(gesture: ResizeGesture, sample: PointerSample) {
		const editor = this.#editor;
		const delta = {
			x: (sample.screen.x - gesture.origin.x) / editor.screenScale,
			y: (sample.screen.y - gesture.origin.y) / editor.screenScale
		};
		const resized = resizeBox(gesture.box, gesture.handle, delta, {
			keepAspectRatio: sample.shiftKey,
			fromCenter: sample.altKey,
			minSize: MIN_FRAME_SIZE
		});
		const snapped =
			sample.shiftKey || sample.altKey
				? { box: resized, guides: [] }
				: snapResizedBox(resized, gesture.handle, gesture.snap);
		const result = resizeFrame(gesture.frame, gesture.box, snapped.box);
		if (
			!editor.store.preview(this.#frameTransaction(m.studio_history_resize(), gesture.id, result))
		)
			return;
		this.guides = snapped.guides;
		gesture.result = result;
	}

	#applyRotate(gesture: RotateGesture, sample: PointerSample) {
		const editor = this.#editor;
		const pointer = editor.toDesign(sample.screen);
		const step = sample.shiftKey ? ROTATION_STEP : undefined;
		const result = rotateFrame(gesture.frame, gesture.center, gesture.origin, pointer, step);
		if (
			editor.store.preview(this.#frameTransaction(m.studio_history_rotate(), gesture.id, result))
		) {
			gesture.result = result;
		}
	}

	#frameTransaction(label: string, id: NodeId, frame: Frame) {
		const editor = this.#editor;
		return { label, operations: frameOperations(editor.document, id, editor.breakpoint, frame) };
	}

	#moveTransaction(frames: ReadonlyMap<NodeId, Frame>, offset: Point) {
		return {
			label: m.studio_history_move(),
			operations: translateFrames(frames, this.#editor.breakpoint, offset)
		};
	}

	#finish() {
		const gesture = this.#gesture;
		const store = this.#editor.store;
		if (gesture?.kind === 'move' && gesture.offset) {
			store.commit(this.#moveTransaction(gesture.frames, gesture.offset));
		} else if (gesture?.kind === 'resize' && gesture.result) {
			store.commit(this.#frameTransaction(m.studio_history_resize(), gesture.id, gesture.result));
		} else if (gesture?.kind === 'rotate' && gesture.result) {
			store.commit(this.#frameTransaction(m.studio_history_rotate(), gesture.id, gesture.result));
		}
	}

	#reset() {
		if (this.#frameRequest !== 0) cancelAnimationFrame(this.#frameRequest);
		this.#frameRequest = 0;
		this.#pending = undefined;
		this.#gesture = undefined;
		this.#pointerId = undefined;
		this.marquee = undefined;
		this.guides = [];
		this.panning = false;
	}
}
