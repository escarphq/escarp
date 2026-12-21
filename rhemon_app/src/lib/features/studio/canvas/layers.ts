// SPDX-License-Identifier: AGPL-3.0-only

import { resolveConnectorLayer } from '#lib/features/documents/connectors.ts';
import { resolveFrame, type ResolvedLayout } from '#lib/features/documents/layout.ts';
import { setFrame, setNodeField, type Operation } from '#lib/features/documents/operations.ts';
import type { DocumentTree } from '#lib/features/documents/tree.ts';
import type {
	ArticleDocument,
	DocumentNode,
	Frames,
	NodeId
} from '#lib/features/documents/types.ts';
import { resolveElement } from '../elements/registry.ts';

export type LayerShift = 'forward' | 'backward' | 'front' | 'back';
export type LayerPlacement = 'above' | 'below';

export function readLayer(node: DocumentNode, layout: ResolvedLayout): number | undefined {
	if (node.type === 'connector') return resolveConnectorLayer(node);
	if (!resolveElement(node).placeable) return undefined;
	const frame = resolveFrame(node.frames as Frames | undefined, layout);
	return frame && Math.round(frame.z);
}

export function setConnectorLayer(id: NodeId, z: number): Operation {
	return setNodeField(id, 'z', z === 0 ? undefined : z);
}

export function listStackingOrder(
	document: ArticleDocument,
	tree: DocumentTree,
	layout: ResolvedLayout,
	members: ReadonlySet<NodeId>
): NodeId[] {
	const layers: { id: NodeId; z: number; index: number }[] = [];
	tree.order.forEach((id, index) => {
		const z = members.has(id) ? readLayer(document.nodes[id], layout) : undefined;
		if (z !== undefined) layers.push({ id, z, index });
	});
	layers.sort((a, b) => a.z - b.z || a.index - b.index);
	return layers.map((layer) => layer.id);
}

function swapLayers(order: NodeId[], lower: number) {
	[order[lower], order[lower + 1]] = [order[lower + 1], order[lower]];
}

function raiseLayers(order: readonly NodeId[], selected: ReadonlySet<NodeId>): NodeId[] {
	const next = [...order];
	for (let index = next.length - 2; index >= 0; index -= 1) {
		if (selected.has(next[index]) && !selected.has(next[index + 1])) swapLayers(next, index);
	}
	return next;
}

function lowerLayers(order: readonly NodeId[], selected: ReadonlySet<NodeId>): NodeId[] {
	const next = [...order];
	for (let index = 0; index < next.length - 1; index += 1) {
		if (!selected.has(next[index]) && selected.has(next[index + 1])) swapLayers(next, index);
	}
	return next;
}

export function shiftLayers(
	order: readonly NodeId[],
	selected: ReadonlySet<NodeId>,
	shift: LayerShift
): NodeId[] {
	const moving = order.filter((id) => selected.has(id));
	const resting = order.filter((id) => !selected.has(id));
	switch (shift) {
		case 'front':
			return [...resting, ...moving];
		case 'back':
			return [...moving, ...resting];
		case 'forward':
			return raiseLayers(order, selected);
		case 'backward':
			return lowerLayers(order, selected);
	}
}

export function placeLayers(
	order: readonly NodeId[],
	selected: ReadonlySet<NodeId>,
	anchorId: NodeId,
	placement: LayerPlacement
): NodeId[] {
	if (selected.has(anchorId)) return [...order];
	const moving = order.filter((id) => selected.has(id));
	const resting = order.filter((id) => !selected.has(id));
	const anchorIndex = resting.indexOf(anchorId);
	if (anchorIndex === -1) return [...order];
	return resting.toSpliced(placement === 'above' ? anchorIndex + 1 : anchorIndex, 0, ...moving);
}

export function restackLayers(
	document: ArticleDocument,
	order: readonly NodeId[],
	layout: ResolvedLayout
): Operation[] {
	return order.flatMap((id, z) => {
		const node = document.nodes[id];
		if (node.type === 'connector') {
			return resolveConnectorLayer(node) === z ? [] : [setConnectorLayer(id, z)];
		}
		const frame = resolveFrame(node.frames as Frames | undefined, layout);
		if (!frame || frame.z === z) return [];
		return [setFrame(id, layout.source, { ...frame, z })];
	});
}
