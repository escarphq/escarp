// SPDX-License-Identifier: AGPL-3.0-only

import {
	CONNECTOR_SIDES,
	findAnchor,
	routeConnector,
	type ConnectorAttachment,
	type ConnectorBox,
	type ConnectorGeometry
} from '#lib/features/documents/connector-geometry.ts';
import {
	createConnectorSpace,
	locateConnectorBox,
	resolveConnector,
	type ResolvedConnectorStroke
} from '#lib/features/documents/connectors.ts';
import type { ConnectorSide, NodeId } from '#lib/features/documents/types.ts';
import type { CanvasEditor } from '../canvas/canvas-editor.svelte.ts';
import { containsPoint, type Point } from '../canvas/geometry.ts';
import type { PointerSample, PointerTool } from '../canvas/interaction.svelte.ts';
import { locateConnectable } from './connections.ts';
import {
	connectNodes,
	DEFAULT_CONNECTOR_STROKE,
	DEFAULT_END_MARKER,
	reattachConnector,
	type ConnectorEndName
} from './connector-actions.ts';

export interface ConnectorTarget {
	id: NodeId;
	side?: ConnectorSide;
}

export interface ConnectorPreview {
	geometry: ConnectorGeometry;
	stroke: ResolvedConnectorStroke;
}

interface CreateGesture {
	kind: 'create';
	from: ConnectorTarget;
	awaitsClick: boolean;
}

interface ReattachGesture {
	kind: 'reattach';
	id: NodeId;
	end: ConnectorEndName;
}

const ANCHOR_REACH = 14;
const MOUSE_REACH = 8;
const TOUCH_REACH = 16;
const DRAG_THRESHOLD = 3;

function distanceBetween(a: Point, b: Point): number {
	return Math.hypot(a.x - b.x, a.y - b.y);
}

export class ConnectorTool implements PointerTool {
	readonly #editor: CanvasEditor;
	readonly #onCreated: () => void;
	#pressed: Point | undefined;
	#moved = false;
	#gesture = $state.raw<CreateGesture | ReattachGesture | undefined>();
	#pointer = $state.raw<Point>({ x: 0, y: 0 });

	active = $state(false);
	target = $state.raw<ConnectorTarget | undefined>();

	readonly boxes: ReadonlyMap<NodeId, ConnectorBox> | undefined = $derived.by(() =>
		this.attaching
			? locateConnectable(this.#createSpace(), this.#editor.scope, this.#editor.members)
			: undefined
	);
	readonly source: ConnectorTarget | undefined = $derived(
		this.#gesture?.kind === 'create' ? this.#gesture.from : undefined
	);
	readonly preview: ConnectorPreview | undefined = $derived.by(() => this.#buildPreview());
	readonly selected: { id: NodeId; geometry: ConnectorGeometry } | undefined = $derived.by(() => {
		const [id] = this.#editor.selectedIds;
		const geometry = this.#editor.connectors.get(id);
		return geometry && this.#editor.selectedIds.length === 1 ? { id, geometry } : undefined;
	});

	constructor(editor: CanvasEditor, onCreated: () => void) {
		this.#editor = editor;
		this.#onCreated = onCreated;
	}

	get attaching(): boolean {
		return this.active || this.#gesture !== undefined;
	}

	setEnabled(enabled: boolean) {
		const editor = this.#editor;
		this.cancel();
		this.active = enabled;
		if (!enabled) return;
		if (editor.scoped) editor.enterScope(editor.scope);
		else editor.selection.clear();
	}

	press(sample: PointerSample): boolean {
		if (!this.active) return this.#pressEnd(sample);
		this.#follow(sample);
		this.#pressed = sample.screen;
		this.#moved = false;
		if (!this.#gesture && this.target) {
			this.#gesture = { kind: 'create', from: this.target, awaitsClick: false };
		}
		return true;
	}

	drag(samples: readonly PointerSample[]) {
		const sample = samples.at(-1);
		if (!sample || !this.#pressed) return;
		if (distanceBetween(sample.screen, this.#pressed) >= DRAG_THRESHOLD) this.#moved = true;
		if (this.#moved || this.#gesture?.kind === 'create') this.#follow(sample);
	}

	release() {
		const gesture = this.#gesture;
		const target = this.target;
		this.#pressed = undefined;
		if (gesture?.kind === 'reattach') {
			this.cancel();
			if (target && this.#moved) {
				const { document, store } = this.#editor;
				store.commit(reattachConnector(document, gesture.id, gesture.end, target));
			}
			return;
		}
		if (!gesture) return;
		if (target && target.id !== gesture.from.id) {
			this.cancel();
			if (connectNodes(this.#editor, toEnd(gesture.from), toEnd(target))) this.#onCreated();
			return;
		}
		if (gesture.awaitsClick || this.#moved) this.cancel();
		else this.#gesture = { ...gesture, awaitsClick: true };
	}

	cancel() {
		this.#gesture = undefined;
		this.#pressed = undefined;
		this.target = undefined;
	}

	hover(sample: PointerSample) {
		this.#follow(sample);
	}

	#pressEnd({ screen, touch }: PointerSample): boolean {
		const editor = this.#editor;
		const selected = this.selected;
		if (!selected || !editor.can(selected.id, 'delete')) return false;
		const reach = touch ? TOUCH_REACH : MOUSE_REACH;
		const { points } = selected.geometry;
		const ends = [
			{ end: 'to' as const, distance: distanceBetween(editor.toScreen(points.at(-1)!), screen) },
			{ end: 'from' as const, distance: distanceBetween(editor.toScreen(points[0]), screen) }
		];
		const [nearest] = ends.sort((a, b) => a.distance - b.distance);
		if (nearest.distance > reach) return false;
		this.#pressed = screen;
		this.#moved = false;
		this.#pointer = editor.toDesign(screen);
		this.#gesture = { kind: 'reattach', id: selected.id, end: nearest.end };
		return true;
	}

	#follow({ screen }: PointerSample) {
		this.#pointer = this.#editor.toDesign(screen);
		this.target = this.#findTarget(this.#pointer);
	}

	#findOppositeEnd(): NodeId | undefined {
		const gesture = this.#gesture;
		if (gesture?.kind !== 'reattach') return undefined;
		const connector = resolveConnector(this.#editor.document.nodes[gesture.id]);
		return connector?.[gesture.end === 'from' ? 'to' : 'from'].node;
	}

	#findTarget(design: Point): ConnectorTarget | undefined {
		const editor = this.#editor;
		const reach = ANCHOR_REACH / editor.screenScale;
		const opposite = this.#findOppositeEnd();
		for (const id of editor.hitOrder) {
			const box = this.boxes?.get(id);
			const outline = editor.boxes.get(id);
			if (!box || !outline || id === opposite) continue;
			const [nearest] = CONNECTOR_SIDES.map((side) => ({
				side,
				distance: distanceBetween(findAnchor(box, side), design)
			})).sort((a, b) => a.distance - b.distance);
			if (nearest.distance <= reach) return { id, side: nearest.side };
			if (containsPoint(outline, design)) return { id };
		}
		return undefined;
	}

	#createSpace() {
		const { document, tree, breakpoint, containers } = this.#editor;
		return createConnectorSpace(document, tree, breakpoint, containers);
	}

	#attach({ id, side }: ConnectorTarget): ConnectorAttachment | undefined {
		const box =
			this.boxes?.get(id) ?? locateConnectorBox(this.#createSpace(), this.#editor.scope, id);
		return box && { box, side };
	}

	#attachPointer(): ConnectorAttachment {
		return (
			(this.target && this.#attach(this.target)) ?? {
				box: { center: this.#pointer, width: 0, height: 0, rotation: 0 }
			}
		);
	}

	#buildPreview(): ConnectorPreview | undefined {
		const gesture = this.#gesture;
		if (gesture?.kind === 'create') {
			const from = this.#attach(gesture.from);
			if (!from || this.target?.id === gesture.from.id) return undefined;
			const stroke = DEFAULT_CONNECTOR_STROKE;
			const geometry = routeConnector(from, this.#attachPointer(), {
				route: 'straight',
				width: stroke.width,
				end: DEFAULT_END_MARKER
			});
			return geometry && { geometry, stroke };
		}
		if (gesture?.kind !== 'reattach') return undefined;
		const connector = resolveConnector(this.#editor.document.nodes[gesture.id]);
		if (!connector) return undefined;
		const { stroke, start, end, route } = connector;
		const moving = this.#attachPointer();
		const from = gesture.end === 'from' ? moving : this.#attach(toTarget(connector.from));
		const to = gesture.end === 'to' ? moving : this.#attach(toTarget(connector.to));
		const geometry =
			from && to && routeConnector(from, to, { route, start, end, width: stroke.width });
		return geometry && { geometry, stroke };
	}
}

function toEnd({ id, side }: ConnectorTarget) {
	return side === undefined ? { node: id } : { node: id, side };
}

function toTarget({ node, side }: { node: NodeId; side?: ConnectorSide }): ConnectorTarget {
	return { id: node, side };
}
