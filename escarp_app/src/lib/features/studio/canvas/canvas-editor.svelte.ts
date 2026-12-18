// SPDX-License-Identifier: AGPL-3.0-only

import { resolveFrame, resolveLayouts } from '#lib/features/documents/layout.ts';
import { buildDocumentTree, listReadingOrder } from '#lib/features/documents/tree.ts';
import type { ArticleDocument, Breakpoint, Frames, NodeId } from '#lib/features/documents/types.ts';
import { DocumentStore } from '../core/document-store.svelte.ts';
import { Selection } from '../core/selection.svelte.ts';
import { canPerform, type CanvasAction } from '../elements/registry.ts';
import type { Box, Point } from './geometry.ts';
import { listStackingOrder } from './layers.ts';
import { combineBoxes, EMPTY_MEASUREMENT, type StageMeasurement } from './measure.ts';
import { Viewport } from './viewport.svelte.ts';

export type LayoutMode = 'own' | 'inherited' | 'flow';

export interface TextEditRequest {
	id: NodeId;
	point: Point | undefined;
}

const PREVIEW_WIDTHS: Readonly<Record<Breakpoint, number>> = {
	compact: 375,
	medium: 800,
	wide: 1280
};

const PREFERRED_BREAKPOINTS: readonly Breakpoint[] = ['wide', 'medium', 'compact'];

export class CanvasEditor {
	readonly store: DocumentStore;
	readonly selection = new Selection();
	readonly viewport = new Viewport();

	breakpoint = $state<Breakpoint>('wide');
	gridSnapping = $state(false);
	readerPreview = $state(false);
	hoveredId = $state<NodeId | undefined>(undefined);
	textEdit = $state.raw<TextEditRequest | undefined>(undefined);
	measurement = $state.raw<StageMeasurement>(EMPTY_MEASUREMENT);

	readonly document = $derived.by(() => this.store.document);
	readonly tree = $derived(buildDocumentTree(this.document));
	readonly container = $derived(this.document.nodes[this.document.root]);
	readonly layouts = $derived(resolveLayouts(this.container));
	readonly layout = $derived(this.layouts[this.breakpoint]);
	readonly layoutMode: LayoutMode = $derived(
		!this.layout ? 'flow' : this.layout.source === this.breakpoint ? 'own' : 'inherited'
	);
	readonly editable = $derived(this.layoutMode === 'own');
	readonly stageWidth = $derived(
		this.layout?.source === this.breakpoint ? this.layout.width : PREVIEW_WIDTHS[this.breakpoint]
	);
	readonly designScale = $derived(this.layout ? this.stageWidth / this.layout.width : 1);
	readonly stackingOrder = $derived(
		this.layout ? listStackingOrder(this.document, this.tree, this.layout) : []
	);
	readonly boxes: ReadonlyMap<NodeId, Box> = $derived(
		combineBoxes(this.measurement, (id) =>
			Object.hasOwn(this.document.nodes, id) ? (this.frameOf(id)?.rotation ?? 0) : undefined
		)
	);
	readonly hitOrder: readonly NodeId[] = $derived.by(() => this.#listHitOrder());
	readonly selectedIds: readonly NodeId[] = $derived(
		this.selection.ids.filter((id) => this.boxes.has(id) && this.can(id, 'select'))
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
		return action === 'select' || action === 'editText' || this.editable;
	}

	frameOf(id: NodeId) {
		if (!this.layout) return undefined;
		return resolveFrame(this.document.nodes[id]?.frames as Frames | undefined, this.layout);
	}

	toScreen(design: Point): Point {
		const { origin } = this.measurement;
		return this.viewport.toScreen({
			x: origin.x + design.x * this.designScale,
			y: origin.y + design.y * this.designScale
		});
	}

	toDesign(screen: Point): Point {
		const { origin } = this.measurement;
		const stage = this.viewport.toStage(screen);
		return {
			x: (stage.x - origin.x) / this.designScale,
			y: (stage.y - origin.y) / this.designScale
		};
	}

	get screenScale(): number {
		return this.viewport.zoom * this.designScale;
	}

	#listHitOrder(): NodeId[] {
		const order = this.layout ? this.stackingOrder : listReadingOrder(this.document, this.tree);
		return order.filter((id) => this.boxes.has(id)).reverse();
	}
}
