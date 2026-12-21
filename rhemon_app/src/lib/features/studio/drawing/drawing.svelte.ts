// SPDX-License-Identifier: AGPL-3.0-only

import { m } from '#lib/paraglide/messages.js';
import { generateUuidV7 } from '#lib/features/documents/ids.ts';
import { insertNode, setNodeField, type Transaction } from '#lib/features/documents/operations.ts';
import {
	countPathPoints,
	MAX_DOCUMENT_PATH_POINTS,
	MAX_PATH_POINTS,
	MIN_PATH_POINTS,
	resolvePath
} from '#lib/features/documents/paths.ts';
import type { NodeId, PathNode, PathPoint } from '#lib/features/documents/types.ts';
import type { CanvasEditor } from '../canvas/canvas-editor.svelte.ts';
import { deleteNodes } from '../connectors/connections.ts';
import { constrainToAxis } from '../canvas/gestures.ts';
import type { Point } from '../canvas/geometry.ts';
import type { PointerSample, PointerTool } from '../canvas/interaction.svelte.ts';
import { fitFreehandPath } from './freehand.ts';
import {
	distanceBetween,
	insertPathPoint,
	isSmoothPoint,
	locateOnPath,
	movePathHandle,
	movePathPoint,
	sharpenPathPoint,
	smoothPathPoint
} from './path-geometry.ts';
import {
	createPathNode,
	DEFAULT_STROKE,
	replacePathPoints,
	toDesignPath,
	toPathPoints,
	type PathPlacement,
	type PathStyle
} from './path-nodes.ts';

export type DrawingToolId = 'pencil' | 'pen';
export type PointKind = 'smooth' | 'corner';
export type HandleSide = 'in' | 'out';

export interface ActivePath {
	id: NodeId;
	node: PathNode;
	placement: PathPlacement;
	points: readonly PathPoint[];
	closed: boolean;
}

interface AppendGesture {
	kind: 'append';
	id: NodeId;
	path: ActivePath | undefined;
	position: Point;
	handle: Point | undefined;
}

interface CloseGesture {
	kind: 'close';
	path: ActivePath;
	handle: Point | undefined;
}

interface PointGesture {
	kind: 'point';
	label: string;
	path: ActivePath;
	points: readonly PathPoint[];
	index: number;
	origin: Point;
	changed: boolean;
}

interface HandleGesture {
	kind: 'handle';
	path: ActivePath;
	index: number;
	side: HandleSide;
	result: readonly PathPoint[] | undefined;
}

interface SelectedPoint {
	index: number;
	pointCount: number;
}

type DrawingGesture =
	| { kind: 'stroke' }
	| { kind: 'start' }
	| AppendGesture
	| CloseGesture
	| PointGesture
	| HandleGesture;

const MOUSE_REACH = 8;
const TOUCH_REACH = 16;
const DRAG_THRESHOLD = 3;
const FREEHAND_TOLERANCE = 1.5;
const ANGLE_STEP = Math.PI / 4;
const NUDGE_STEP = 1;
const NUDGE_LARGE_STEP = 10;

const NUDGES: Readonly<Record<string, Point>> = {
	ArrowLeft: { x: -1, y: 0 },
	ArrowRight: { x: 1, y: 0 },
	ArrowUp: { x: 0, y: -1 },
	ArrowDown: { x: 0, y: 1 }
};

export const DEFAULT_PATH_STYLE: PathStyle = {
	stroke: DEFAULT_STROKE,
	fill: undefined
};

function constrainAngle(origin: Point, position: Point): Point {
	const distance = distanceBetween(origin, position);
	const angle =
		Math.round(Math.atan2(position.y - origin.y, position.x - origin.x) / ANGLE_STEP) * ANGLE_STEP;
	return { x: origin.x + Math.cos(angle) * distance, y: origin.y + Math.sin(angle) * distance };
}

function withSymmetricHandles(position: Point, handle: Point | undefined): PathPoint {
	if (!handle) return { x: position.x, y: position.y };
	return { x: position.x, y: position.y, in: { x: -handle.x, y: -handle.y }, out: { ...handle } };
}

export class Drawing implements PointerTool {
	readonly #editor: CanvasEditor;
	readonly #leaveTool: () => void;
	#gesture: DrawingGesture | undefined;

	tool = $state<DrawingToolId | undefined>();
	style = $state.raw<PathStyle>(DEFAULT_PATH_STYLE);
	stroke = $state.raw<readonly Point[]>([]);
	pointer = $state.raw<Point | undefined>();
	notice = $state<string | undefined>();
	editId = $state<NodeId | undefined>();
	#start = $state.raw<PathPoint | undefined>();
	#penId = $state<NodeId | undefined>();
	#selectedPoint = $state.raw<SelectedPoint | undefined>();

	readonly penPath: ActivePath | undefined = $derived.by(() => {
		const path = this.#readPath(this.#penId);
		return path?.closed ? undefined : path;
	});
	readonly start: PathPoint | undefined = $derived.by(() => {
		const { store } = this.#editor;
		const pathId = this.#penId;
		const deleted = pathId !== undefined && !store.document.nodes[pathId];
		return deleted && store.redoLabel === undefined ? undefined : this.#start;
	});
	readonly editPath: ActivePath | undefined = $derived.by(() => {
		const { ids } = this.#editor.selection;
		if (this.tool || this.#editor.readerPreview || ids.length !== 1) return undefined;
		return ids[0] === this.editId ? this.#readPath(this.editId) : undefined;
	});
	readonly pointIndex: number | undefined = $derived.by(() => {
		const selected = this.#selectedPoint;
		return selected && selected.pointCount === this.editPath?.points.length
			? selected.index
			: undefined;
	});

	constructor(editor: CanvasEditor, leaveTool: () => void) {
		this.#editor = editor;
		this.#leaveTool = leaveTool;
	}

	get active(): boolean {
		return this.tool !== undefined || this.editPath !== undefined;
	}

	get toolStyle(): PathStyle {
		if (this.tool !== 'pencil' || this.style.stroke) return this.style;
		return { ...this.style, stroke: DEFAULT_STROKE };
	}

	get pointKind(): PointKind | undefined {
		if (this.pointIndex === undefined) return undefined;
		return isSmoothPoint(this.editPath!.points[this.pointIndex]) ? 'smooth' : 'corner';
	}

	get closing(): boolean {
		const path = this.penPath;
		return (
			path !== undefined &&
			this.pointer !== undefined &&
			this.#isNear(path.points[0], this.pointer, MOUSE_REACH)
		);
	}

	setTool(tool: DrawingToolId | undefined) {
		const editor = this.#editor;
		this.release();
		this.tool = tool;
		this.#resetPen();
		this.notice = undefined;
		if (!tool) return;
		this.finishEdit();
		if (editor.scoped) editor.enterScope(editor.scope);
		else editor.selection.clear();
	}

	canEdit(id: NodeId): boolean {
		const editor = this.#editor;
		return editor.document.nodes[id]?.type === 'path' && editor.editable && !editor.readerPreview;
	}

	startEdit(id: NodeId) {
		if (!this.canEdit(id)) return;
		this.#leaveTool();
		this.#editor.selection.replace([id]);
		this.editId = id;
		this.#selectedPoint = undefined;
	}

	finishEdit() {
		this.editId = undefined;
		this.#selectedPoint = undefined;
	}

	press(sample: PointerSample): boolean {
		this.notice = undefined;
		if (this.tool === 'pencil') this.#pressPencil(sample);
		else if (this.tool === 'pen') this.#pressPen(sample);
		else return this.#pressEdit(sample);
		return true;
	}

	drag(samples: readonly PointerSample[]) {
		const gesture = this.#gesture;
		const sample = samples.at(-1);
		if (!gesture || !sample) return;
		if (this.#isOutdated(gesture)) return this.cancel();
		switch (gesture.kind) {
			case 'stroke':
				this.stroke = [
					...this.stroke,
					...samples.map(({ screen }) => this.#editor.toDesign(screen))
				];
				return;
			case 'start': {
				const start = this.#start;
				if (start) this.#start = withSymmetricHandles(start, this.#readHandle(start, sample));
				return;
			}
			case 'append': {
				const handle = this.#readHandle(gesture.position, sample);
				const transaction = this.#appendTransaction({ ...gesture, handle });
				if (this.#editor.store.preview(transaction)) gesture.handle = handle;
				return;
			}
			case 'close': {
				const handle = this.#readHandle(gesture.path.points[0], sample);
				const transaction = this.#closeTransaction({ ...gesture, handle });
				if (this.#editor.store.preview(transaction)) gesture.handle = handle;
				return;
			}
			case 'point':
				return this.#dragPoint(gesture, sample);
			case 'handle':
				return this.#dragHandle(gesture, sample);
		}
	}

	release() {
		const gesture = this.#gesture;
		const { store } = this.#editor;
		if (gesture && this.#isOutdated(gesture)) return this.cancel();
		this.#gesture = undefined;
		switch (gesture?.kind) {
			case 'stroke':
				return this.#finishStroke();
			case 'append':
				store.commit(this.#appendTransaction(gesture));
				return;
			case 'close':
				store.commit(this.#closeTransaction(gesture));
				this.finishPen(gesture.path.id);
				return;
			case 'point':
				if (gesture.changed) {
					store.commit(this.#pointsTransaction(gesture.label, gesture.path, gesture.points));
				}
				return;
			case 'handle':
				if (gesture.result) {
					store.commit(
						this.#pointsTransaction(m.studio_history_adjust_curve(), gesture.path, gesture.result)
					);
				}
		}
	}

	cancel() {
		const gesture = this.#gesture;
		this.#gesture = undefined;
		this.stroke = [];
		if (gesture?.kind === 'start') this.#start = undefined;
		if (gesture?.kind === 'append' && !gesture.path) this.#penId = undefined;
		if (gesture) this.#editor.store.cancelPreview();
	}

	hover(sample: PointerSample) {
		if (this.tool !== 'pen') return;
		const position = this.#editor.toDesign(sample.screen);
		const previous = this.penPath?.points.at(-1) ?? this.start;
		this.pointer = sample.shiftKey && previous ? constrainAngle(previous, position) : position;
	}

	doublePress(screen: Point) {
		const path = this.editPath;
		if (!path) return;
		const index = this.#findPoint(path.points, this.#editor.toDesign(screen), TOUCH_REACH);
		if (index === undefined) return;
		this.#selectPoint(index, path.points);
		this.setPointKind(this.pointKind === 'smooth' ? 'corner' : 'smooth');
	}

	handleKey(event: KeyboardEvent): boolean {
		const modified = event.ctrlKey || event.metaKey;
		if (modified && !event.shiftKey && event.key.toLowerCase() === 'z') {
			return this.#takeBackGesture() || this.#takeBackStart();
		}
		if (modified || event.altKey) return false;
		switch (event.key) {
			case 'Escape':
				return this.#finishActive();
			case 'Enter':
				return this.#finishActive() || this.#editSelected();
			case 'Delete':
			case 'Backspace':
				if (this.pointIndex === undefined) return false;
				this.removePoint();
				return true;
			default:
				return this.#nudgePoint(NUDGES[event.key], event.shiftKey);
		}
	}

	finishPen(id?: NodeId) {
		this.release();
		const pathId = id ?? this.penPath?.id;
		this.#resetPen();
		if (pathId === undefined) return;
		this.#leaveTool();
		this.#editor.selection.replace([pathId]);
	}

	setPointKind(kind: PointKind) {
		const path = this.editPath;
		const index = this.pointIndex;
		if (!path || index === undefined) return;
		const smooth = kind === 'smooth';
		const points = smooth
			? smoothPathPoint(path.points, path.closed, index)
			: sharpenPathPoint(path.points, index);
		const label = smooth ? m.studio_history_smooth_point() : m.studio_history_sharpen_point();
		this.#editor.store.commit(this.#pointsTransaction(label, path, points));
	}

	removePoint() {
		const path = this.editPath;
		const index = this.pointIndex;
		if (!path || index === undefined) return;
		const { store, selection } = this.#editor;
		this.#selectedPoint = undefined;
		if (path.points.length <= MIN_PATH_POINTS) {
			this.finishEdit();
			store.commit({
				label: m.studio_command_delete(),
				operations: deleteNodes(store.document, [path.id])
			});
			selection.clear();
			return;
		}
		store.commit(
			this.#pointsTransaction(
				m.studio_history_remove_point(),
				path,
				path.points.toSpliced(index, 1)
			)
		);
	}

	#readPath(id: NodeId | undefined): ActivePath | undefined {
		const editor = this.#editor;
		if (id === undefined || !editor.editable || !editor.members.has(id)) return undefined;
		const node = editor.document.nodes[id];
		const path = node?.type === 'path' ? resolvePath(node) : undefined;
		const frame = editor.frameOf(id);
		if (!path || !frame) return undefined;
		const placement = {
			box: { ...frame, rotation: frame.rotation ?? 0 },
			width: path.width,
			height: path.height
		};
		return {
			id,
			node: node as PathNode,
			placement,
			points: toDesignPath(placement, path.points),
			closed: path.closed
		};
	}

	#resetPen() {
		this.#penId = undefined;
		this.#start = undefined;
		this.pointer = undefined;
	}

	#selectPoint(index: number, points: readonly PathPoint[]) {
		this.#selectedPoint = { index, pointCount: points.length };
	}

	#isOutdated(gesture: DrawingGesture): boolean {
		if (gesture.kind === 'stroke') return false;
		if (gesture.kind === 'start') return this.#start === undefined;
		const { path } = gesture;
		if (!path) return this.#start === undefined;
		return this.#editor.store.committedDocument.nodes[path.id] !== path.node;
	}

	#isNear(point: Point, position: Point, reach: number): boolean {
		return distanceBetween(point, position) <= reach / this.#editor.screenScale;
	}

	#readHandle(origin: Point, sample: PointerSample): Point | undefined {
		const pointer = this.#editor.toDesign(sample.screen);
		if (this.#isNear(origin, pointer, DRAG_THRESHOLD)) return undefined;
		const position = sample.shiftKey ? constrainAngle(origin, pointer) : pointer;
		return { x: position.x - origin.x, y: position.y - origin.y };
	}

	#refusePoints(path: ActivePath | undefined): boolean {
		const added = path ? 1 : MIN_PATH_POINTS;
		const total = countPathPoints(this.#editor.store.committedDocument) + added;
		if (path && path.points.length >= MAX_PATH_POINTS)
			this.notice = m.studio_drawing_path_limit({ limit: MAX_PATH_POINTS });
		else if (total > MAX_DOCUMENT_PATH_POINTS) this.notice = m.studio_blocker_point_limit();
		return this.notice !== undefined;
	}

	#pressPencil(sample: PointerSample) {
		const editor = this.#editor;
		editor.leaveScopeAt(sample.screen);
		if (!editor.editable) return;
		this.#gesture = { kind: 'stroke' };
		this.stroke = [editor.toDesign(sample.screen)];
	}

	#finishStroke() {
		const editor = this.#editor;
		const points = fitFreehandPath(this.stroke, FREEHAND_TOLERANCE / editor.screenScale);
		this.stroke = [];
		const total = countPathPoints(editor.store.committedDocument) + points.length;
		if (total > MAX_DOCUMENT_PATH_POINTS) {
			this.notice = m.studio_blocker_point_limit();
			return;
		}
		editor.store.commit(this.#insertTransaction(m.studio_history_draw(), generateUuidV7(), points));
	}

	#pressPen(sample: PointerSample) {
		const editor = this.#editor;
		const reach = sample.touch ? TOUCH_REACH : MOUSE_REACH;
		const position = editor.toDesign(sample.screen);
		const path = this.penPath;
		this.pointer = undefined;
		if (!path && !this.start) {
			this.#resetPen();
			editor.leaveScopeAt(sample.screen);
			if (!editor.editable) return;
			const { x, y } = editor.toDesign(sample.screen);
			this.#start = { x, y };
			this.#gesture = { kind: 'start' };
			return;
		}
		const points = path?.points ?? [this.start!];
		const last = points[points.length - 1];
		if (path && this.#isNear(points[0], position, reach)) {
			const gesture: CloseGesture = { kind: 'close', path, handle: undefined };
			if (editor.store.preview(this.#closeTransaction(gesture))) this.#gesture = gesture;
			return;
		}
		if (this.#isNear(last, position, reach)) {
			if (path) this.finishPen();
			return;
		}
		if (this.#refusePoints(path)) return;
		const gesture: AppendGesture = {
			kind: 'append',
			id: path?.id ?? generateUuidV7(),
			path,
			position: sample.shiftKey ? constrainAngle(last, position) : position,
			handle: undefined
		};
		if (!editor.store.preview(this.#appendTransaction(gesture))) return;
		this.#gesture = gesture;
		this.#penId = gesture.id;
	}

	#pressEdit(sample: PointerSample): boolean {
		const editor = this.#editor;
		const path = this.editPath;
		if (!path) return false;
		const reach = sample.touch ? TOUCH_REACH : MOUSE_REACH;
		const origin = editor.toDesign(sample.screen);
		const side = this.#findHandle(path.points, origin, reach);
		if (side) {
			this.#gesture = { kind: 'handle', path, index: this.pointIndex!, side, result: undefined };
			return true;
		}
		const index = this.#findPoint(path.points, origin, reach);
		if (index !== undefined) {
			this.#selectPoint(index, path.points);
			this.#gesture = {
				kind: 'point',
				label: m.studio_history_move_point(),
				path,
				points: path.points,
				index,
				origin,
				changed: false
			};
			return true;
		}
		const location = locateOnPath(path.points, path.closed, origin);
		const strokeReach = (path.node.stroke?.width ?? 0) / 2;
		if (!location || location.distance > reach / editor.screenScale + strokeReach) {
			this.finishEdit();
			return false;
		}
		if (this.#refusePoints(path)) return true;
		const points = insertPathPoint(path.points, location);
		const inserted = location.segment + 1;
		if (!editor.store.preview(this.#pointsTransaction(m.studio_history_add_point(), path, points)))
			return true;
		this.#gesture = {
			kind: 'point',
			label: m.studio_history_add_point(),
			path,
			points,
			index: inserted,
			origin,
			changed: true
		};
		this.#selectPoint(inserted, points);
		return true;
	}

	#findPoint(points: readonly PathPoint[], position: Point, reach: number): number | undefined {
		let nearest: number | undefined;
		points.forEach((point, index) => {
			if (!this.#isNear(point, position, reach)) return;
			const closer =
				nearest === undefined ||
				distanceBetween(point, position) < distanceBetween(points[nearest], position);
			if (closer) nearest = index;
		});
		return nearest;
	}

	#findHandle(
		points: readonly PathPoint[],
		position: Point,
		reach: number
	): HandleSide | undefined {
		if (this.pointIndex === undefined) return undefined;
		const point = points[this.pointIndex];
		return (['out', 'in'] as const).find((side) => {
			const handle = point[side];
			if (!handle) return false;
			const knob = { x: point.x + handle.x, y: point.y + handle.y };
			return (
				this.#isNear(knob, position, reach) &&
				distanceBetween(knob, position) < distanceBetween(point, position)
			);
		});
	}

	#dragPoint(gesture: PointGesture, sample: PointerSample) {
		const editor = this.#editor;
		const pointer = editor.toDesign(sample.screen);
		const anchor = gesture.path.points;
		if (!gesture.changed && this.#isNear(gesture.origin, pointer, DRAG_THRESHOLD)) return;
		const base =
			gesture.label === m.studio_history_add_point() ? gesture.origin : anchor[gesture.index];
		const offset = { x: pointer.x - gesture.origin.x, y: pointer.y - gesture.origin.y };
		const constrained = sample.shiftKey ? constrainToAxis(offset) : offset;
		const points = movePathPoint(gesture.points, gesture.index, {
			x: base.x + constrained.x,
			y: base.y + constrained.y
		});
		const transaction = this.#pointsTransaction(gesture.label, gesture.path, points);
		if (!editor.store.preview(transaction)) return;
		gesture.changed = true;
		gesture.points = points;
	}

	#dragHandle(gesture: HandleGesture, sample: PointerSample) {
		const { path, index, side } = gesture;
		const keepSmooth = isSmoothPoint(path.points[index]) && !sample.altKey;
		const result = movePathHandle(
			path.points,
			index,
			side,
			this.#editor.toDesign(sample.screen),
			keepSmooth
		);
		const transaction = this.#pointsTransaction(m.studio_history_adjust_curve(), path, result);
		if (this.#editor.store.preview(transaction)) gesture.result = result;
	}

	#insertTransaction(label: string, id: NodeId, points: readonly PathPoint[]): Transaction {
		const editor = this.#editor;
		const document = editor.store.committedDocument;
		const container = editor.scope;
		const children: unknown = document.nodes[container].children;
		const node = createPathNode(
			document,
			container,
			editor.breakpoint,
			points,
			false,
			this.toolStyle
		);
		return {
			label,
			operations: [insertNode(container, Array.isArray(children) ? children.length : 0, id, node)]
		};
	}

	#pointsTransaction(
		label: string,
		path: ActivePath,
		points: readonly PathPoint[],
		closed = path.closed
	): Transaction {
		const local = toPathPoints(path.placement, points);
		return { label, operations: replacePathPoints(path.id, path.node, local, closed) };
	}

	#appendTransaction({ id, path, position, handle }: AppendGesture): Transaction {
		const point = withSymmetricHandles(position, handle);
		if (path)
			return this.#pointsTransaction(m.studio_history_add_point(), path, [...path.points, point]);
		return this.#insertTransaction(m.studio_history_draw_path(), id, [this.#start!, point]);
	}

	#closeTransaction({ path, handle }: CloseGesture): Transaction {
		const [first, ...rest] = path.points;
		const start = handle ? { ...first, in: { x: -handle.x, y: -handle.y } } : first;
		const transaction = this.#pointsTransaction(
			m.studio_history_close_path(),
			path,
			[start, ...rest],
			true
		);
		const { fill } = this.style;
		if (fill === undefined) return transaction;
		return {
			...transaction,
			operations: [...transaction.operations, setNodeField(path.id, 'fill', fill)]
		};
	}

	#takeBackGesture(): boolean {
		if (!this.#gesture) return false;
		this.cancel();
		return true;
	}

	#takeBackStart(): boolean {
		if (!this.start || this.penPath) return false;
		this.#resetPen();
		return true;
	}

	#finishActive(): boolean {
		if (this.editPath) {
			this.finishEdit();
			return true;
		}
		if (!this.start && !this.penPath) return false;
		this.finishPen();
		return true;
	}

	#editSelected(): boolean {
		const { ids } = this.#editor.selection;
		if (this.tool || ids.length !== 1 || !this.canEdit(ids[0])) return false;
		this.startEdit(ids[0]);
		return true;
	}

	#nudgePoint(direction: Point | undefined, large: boolean): boolean {
		const path = this.editPath;
		const index = this.pointIndex;
		if (!direction || !path || index === undefined) return false;
		const step = large ? NUDGE_LARGE_STEP : NUDGE_STEP;
		const point = path.points[index];
		const points = movePathPoint(path.points, index, {
			x: point.x + direction.x * step,
			y: point.y + direction.y * step
		});
		this.#editor.store.commit(
			this.#pointsTransaction(m.studio_history_move_point(), path, points),
			{
				coalesceKey: `path-point-${path.id}-${index}`
			}
		);
		return true;
	}
}
