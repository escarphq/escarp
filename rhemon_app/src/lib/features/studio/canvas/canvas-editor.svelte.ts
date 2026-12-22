// SPDX-License-Identifier: AGPL-3.0-only

import { m } from '#lib/paraglide/messages.js';
import type { ConnectorGeometry } from '#lib/features/documents/connector-geometry.ts';
import type { FactPart } from '#lib/features/documents/facts.ts';
import {
	mapLayoutContainers,
	resolveFrame,
	resolveLayout,
	resolveColumnGrid,
	resolveLayouts,
	type ResolvedLayout
} from '#lib/features/documents/layout.ts';
import { buildDocumentTree, listReadingOrder } from '#lib/features/documents/tree.ts';
import type {
	ArticleDocument,
	Breakpoint,
	Frame,
	Frames,
	NodeId
} from '#lib/features/documents/types.ts';
import { findCanvas } from '../core/document-height.ts';
import { DocumentStore } from '../core/document-store.svelte.ts';
import { Selection } from '../core/selection.svelte.ts';
import { canPerform, type CanvasAction } from '../elements/registry.ts';
import { containsPoint, type Box, type Point, type Rect } from './geometry.ts';
import { listColumns } from './column-grid.ts';
import { collectFrames, collectHeights, findGrowth, makeRoomBelow, type Growth } from './growth.ts';
import { listStackingOrder } from './layers.ts';
import { mapLayerLocks, type LayerLock } from './locks.ts';
import {
	findCommonContainer,
	listScopeMembers,
	toScopeBoxes,
	type ScopeTransform
} from './scope.ts';
import { combineBoxes, EMPTY_MEASUREMENT, type StageMeasurement } from './measure.ts';
import { isConnector, listDrawnConnectors, withConnectorBoxes } from '../connectors/connections.ts';
import { Viewport } from './viewport.svelte.ts';

export type LayoutMode = 'own' | 'inherited' | 'flow';

export type TextCaret = 'end' | 'all' | { anchor: number; head: number };

export interface TextEditRequest {
	id: NodeId;
	point: Point | undefined;
	elementId?: string;
	part?: FactPart;
	caret?: TextCaret;
}

const PREVIEW_WIDTHS: Readonly<Record<Breakpoint, number>> = {
	compact: 375,
	medium: 800,
	wide: 1280
};

const PREFERRED_BREAKPOINTS: readonly Breakpoint[] = ['wide', 'medium', 'compact'];

const LOCK_PROTECTED_ACTIONS: ReadonlySet<CanvasAction> = new Set([
	'move',
	'resize',
	'rotate',
	'delete'
]);

const IDENTITY_SCOPE: ScopeTransform = { origin: { x: 0, y: 0 }, unit: 1 };

function describeLayoutMode(
	layout: ResolvedLayout | undefined,
	breakpoint: Breakpoint
): LayoutMode {
	if (!layout) return 'flow';
	return layout.source === breakpoint ? 'own' : 'inherited';
}

export class CanvasEditor {
	readonly store: DocumentStore;
	readonly selection = new Selection();
	readonly viewport = new Viewport();

	breakpoint = $state<Breakpoint>('wide');
	gridSnapping = $state(false);
	columnGridVisible = $state(true);
	readerPreview = $state(false);
	hoveredId = $state<NodeId | undefined>(undefined);
	textEdit = $state.raw<TextEditRequest | undefined>(undefined);
	measurement = $state.raw<StageMeasurement>(EMPTY_MEASUREMENT);

	scopeId = $state<NodeId | undefined>(undefined);

	readonly document = $derived.by(() => this.store.document);
	readonly tree = $derived(buildDocumentTree(this.document));
	readonly locks: ReadonlyMap<NodeId, LayerLock> = $derived(
		mapLayerLocks(this.document, this.tree)
	);
	readonly containers: ReadonlyMap<NodeId, NodeId> = $derived(
		mapLayoutContainers(this.document, this.tree)
	);
	readonly articleLayouts = $derived(resolveLayouts(this.document.nodes[this.document.root]));
	readonly articleLayout = $derived(this.articleLayouts[this.breakpoint]);
	readonly articleLayoutMode: LayoutMode = $derived(
		describeLayoutMode(this.articleLayout, this.breakpoint)
	);
	readonly scope: NodeId = $derived.by(() => this.#resolveScope());
	readonly container = $derived(this.document.nodes[this.scope]);
	readonly members: ReadonlySet<NodeId> = $derived(listScopeMembers(this.containers, this.scope));
	readonly layouts = $derived(resolveLayouts(this.container));
	readonly layout = $derived(this.layouts[this.breakpoint]);
	readonly columnGrid = $derived(resolveColumnGrid(this.container, this.breakpoint));
	readonly columns = $derived(
		this.columnGrid && this.layout ? listColumns(this.columnGrid, this.layout.width) : []
	);
	readonly articleHeight = $derived(
		findCanvas(this.document, this.document.root, this.breakpoint)?.height
	);
	readonly canvasArea: Rect | undefined = $derived.by(() => {
		if (!this.layout) return undefined;
		const { width, height, paddingBottom } = this.layout;
		const canvas = findCanvas(this.document, this.scope, this.breakpoint);
		return { x: 0, y: 0, width, height: (canvas?.height ?? height) - paddingBottom };
	});
	readonly layoutMode: LayoutMode = $derived(describeLayoutMode(this.layout, this.breakpoint));
	readonly editable = $derived(this.layoutMode === 'own');
	readonly stageWidth = $derived(
		this.articleLayout?.source === this.breakpoint
			? this.articleLayout.width
			: PREVIEW_WIDTHS[this.breakpoint]
	);
	readonly designScale = $derived(
		this.articleLayout ? this.stageWidth / this.articleLayout.width : 1
	);
	readonly scopeTransform: ScopeTransform = $derived.by(() => this.#measureScope());
	readonly stackingOrder = $derived(
		this.layout ? listStackingOrder(this.document, this.tree, this.layout, this.members) : []
	);
	readonly connectors: ReadonlyMap<NodeId, ConnectorGeometry> = $derived(
		listDrawnConnectors(this.document, this.tree, this.breakpoint, this.members)
	);
	readonly boxes: ReadonlyMap<NodeId, Box> = $derived(
		withConnectorBoxes(
			combineBoxes({ ...this.measurement, rects: this.#scopeRects() }, (id) =>
				Object.hasOwn(this.document.nodes, id) ? (this.frameOf(id)?.rotation ?? 0) : undefined
			),
			this.connectors
		)
	);
	readonly hitOrder: readonly NodeId[] = $derived.by(() => this.#listHitOrder());
	readonly growth: readonly Growth[] = $derived.by(() =>
		findGrowth(this.#listPlacedFrames(), this.#listHeights())
	);
	readonly selectedIds: readonly NodeId[] = $derived(
		this.selection.ids.filter(
			(id) =>
				this.members.has(id) &&
				(this.boxes.has(id) || isConnector(this.document.nodes[id])) &&
				this.can(id, 'select')
		)
	);

	constructor(document: ArticleDocument) {
		this.store = new DocumentStore(document);
		const layouts = resolveLayouts(document.nodes[document.root]);
		this.breakpoint =
			PREFERRED_BREAKPOINTS.find((breakpoint) => layouts[breakpoint]?.source === breakpoint) ??
			'wide';
	}

	can(id: NodeId, action: CanvasAction): boolean {
		const node = this.document.nodes[id];
		if (!node || !canPerform(node, 'canvas', action)) return false;
		if (LOCK_PROTECTED_ACTIONS.has(action) && this.locks.has(id)) return false;
		return action === 'select' || action === 'editText' || this.editable;
	}

	isLocked(id: NodeId): boolean {
		return this.locks.has(id);
	}

	get selectionLocked(): boolean {
		return this.selectedIds.some((id) => this.locks.has(id));
	}

	describeSelectionLock(): string | undefined {
		return this.selectionLocked ? m.studio_blocker_locked() : undefined;
	}

	layoutOf(id: NodeId): ResolvedLayout | undefined {
		const container = this.containers.get(id);
		return container === undefined
			? undefined
			: resolveLayout(this.document.nodes[container], this.breakpoint);
	}

	frameOf(id: NodeId) {
		const layout = this.layoutOf(id);
		if (!layout) return undefined;
		return resolveFrame(this.document.nodes[id]?.frames as Frames | undefined, layout);
	}

	get scoped(): boolean {
		return this.scope !== this.document.root;
	}

	enterScope(id: NodeId) {
		if (this.document.nodes[id]?.type !== 'group') return;
		this.selection.clear();
		this.scopeId = id;
	}

	selectScope() {
		const scope = this.scope;
		if (!this.scoped) return;
		this.#leaveScope(scope);
		this.selection.replace([scope]);
	}

	leaveScopeAt(screen: Point) {
		while (this.scoped) {
			const box = this.boxes.get(this.scope);
			if (box && containsPoint(box, this.toDesign(screen))) return;
			this.selection.clear();
			this.#leaveScope(this.scope);
		}
	}

	#leaveScope(scope: NodeId) {
		const parent = this.containers.get(scope);
		this.scopeId = parent === this.document.root ? undefined : parent;
	}

	toStage(design: Point): Point {
		const { origin: stageOrigin } = this.measurement;
		const { origin, unit } = this.scopeTransform;
		return {
			x: stageOrigin.x + (origin.x + design.x * unit) * this.designScale,
			y: stageOrigin.y + (origin.y + design.y * unit) * this.designScale
		};
	}

	toScreen(design: Point): Point {
		return this.viewport.toScreen(this.toStage(design));
	}

	toDesign(screen: Point): Point {
		const { origin: stageOrigin } = this.measurement;
		const { origin, unit } = this.scopeTransform;
		const stage = this.viewport.toStage(screen);
		return {
			x: ((stage.x - stageOrigin.x) / this.designScale - origin.x) / unit,
			y: ((stage.y - stageOrigin.y) / this.designScale - origin.y) / unit
		};
	}

	get stageScale(): number {
		return this.designScale * this.scopeTransform.unit;
	}

	get screenScale(): number {
		return this.viewport.zoom * this.stageScale;
	}

	#resolveScope(): NodeId {
		const root = this.document.root;
		const common = findCommonContainer(this.selection.ids, this.containers);
		if (common !== undefined) return common;
		const scopeId = this.scopeId;
		if (scopeId !== undefined && this.containers.has(scopeId)) {
			if (this.document.nodes[scopeId].type === 'group') return scopeId;
		}
		return root;
	}

	#measureScope(): ScopeTransform {
		if (this.scope === this.document.root) return IDENTITY_SCOPE;
		const rect = this.measurement.rects.get(this.scope);
		if (!rect) return IDENTITY_SCOPE;
		const unit = this.layout && this.layout.width > 0 ? rect.width / this.layout.width : 1;
		return { origin: { x: rect.x, y: rect.y }, unit: unit > 0 ? unit : 1 };
	}

	#scopeRects() {
		const transform = this.scopeTransform;
		if (transform === IDENTITY_SCOPE) return this.measurement.rects;
		return toScopeBoxes(this.measurement.rects, transform);
	}

	makeRoomBelow(id: NodeId, label: string): boolean {
		const growth = this.growth.find((entry) => entry.id === id);
		if (!growth || !this.layout) return false;
		const operations = makeRoomBelow(this.#listPlacedFrames(), this.layout.source, growth);
		return this.store.commit({ label, operations });
	}

	#listPlacedFrames(): ReadonlyMap<NodeId, Frame> {
		const members = this.layout ? [...this.members] : [];
		const placed = members.filter((id) => !isConnector(this.document.nodes[id]));
		return collectFrames(placed, (id) => this.frameOf(id));
	}

	#listHeights(): ReadonlyMap<NodeId, number> {
		return collectHeights(this.boxes);
	}

	#listHitOrder(): NodeId[] {
		const order = this.layout
			? this.stackingOrder
			: listReadingOrder(this.document, this.tree).filter((id) => this.members.has(id));
		return order.filter((id) => this.boxes.has(id) && !this.locks.has(id)).reverse();
	}
}
