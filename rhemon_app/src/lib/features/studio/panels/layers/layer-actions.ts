// SPDX-License-Identifier: AGPL-3.0-only

import { m } from '#lib/paraglide/messages.js';
import { resolveLayout, type ResolvedLayout } from '#lib/features/documents/layout.ts';
import type { NodeId } from '#lib/features/documents/types.ts';
import { canShiftLayers, shiftSelectedLayers } from '../../canvas/actions.ts';
import {
	listStackingOrder,
	placeLayers,
	restackLayers,
	type LayerPlacement
} from '../../canvas/layers.ts';
import {
	planIndent,
	planOutdent,
	planReadingMove,
	planSiblingMove,
	type LayerMovePlan,
	type ReadingTarget,
	type SiblingDirection
} from '../../canvas/layer-moves.ts';
import type { StudioSession } from '../../session/studio-session.svelte.ts';
import { getLayerTreeState } from './layer-tree-state.svelte.ts';

export type LayerShiftKey = 'up' | 'down' | 'outdent' | 'indent';

function commitPlan(session: StudioSession, plan: LayerMovePlan): boolean {
	if ('blocker' in plan) {
		getLayerTreeState(session).announce(plan.blocker);
		return false;
	}
	if (plan.operations.length === 0) return false;
	return session.editor.store.commit({
		label: m.studio_history_move_layer(),
		operations: plan.operations
	});
}

export function moveLayersInReadingOrder(
	session: StudioSession,
	ids: readonly NodeId[],
	target: ReadingTarget
): boolean {
	return commitPlan(session, planReadingMove(session.editor.document, ids, target));
}

function describeStackingBlocker(session: StudioSession): string | undefined {
	const { editor } = session;
	if (editor.selectionLocked) return m.studio_blocker_locked();
	if (!editor.editable) return session.freeLayoutReason();
	return canShiftLayers(editor) ? undefined : m.studio_layer_order_reason();
}

function shiftInStacking(session: StudioSession, direction: SiblingDirection): boolean {
	const blocker = describeStackingBlocker(session);
	if (blocker) {
		getLayerTreeState(session).announce(blocker);
		return false;
	}
	shiftSelectedLayers(session.editor, direction === 'up' ? 'forward' : 'backward');
	return true;
}

export function shiftLayersByKey(
	session: StudioSession,
	ids: readonly NodeId[],
	key: LayerShiftKey
): boolean {
	const { document } = session.editor;
	const layerTree = getLayerTreeState(session);
	if (layerTree.view === 'stacking') {
		if (key === 'up' || key === 'down') return shiftInStacking(session, key);
		layerTree.announce(m.studio_command_indent_layer_reason());
		return false;
	}
	switch (key) {
		case 'up':
		case 'down':
			return commitPlan(session, planSiblingMove(document, ids, key));
		case 'outdent':
			return commitPlan(session, planOutdent(document, ids));
		case 'indent':
			return commitPlan(session, planIndent(document, ids));
	}
}

type RestackScope = { layout: ResolvedLayout; order: NodeId[] } | { blocker: string };

function listContainerStack(
	session: StudioSession,
	containerId: NodeId,
	layout: ResolvedLayout
): NodeId[] {
	const { editor } = session;
	const members = new Set(
		editor.tree.order.filter((id) => editor.containers.get(id) === containerId)
	);
	return listStackingOrder(editor.document, editor.tree, layout, members);
}

function readRestackScope(
	session: StudioSession,
	ids: readonly NodeId[],
	anchorId: NodeId
): RestackScope {
	const { editor } = session;
	const containerId = editor.containers.get(anchorId);
	if (containerId === undefined || ids.some((id) => editor.containers.get(id) !== containerId)) {
		return { blocker: m.studio_layers_stacking_other_container() };
	}
	if (ids.some((id) => editor.isLocked(id))) return { blocker: m.studio_blocker_locked() };
	const layout = resolveLayout(editor.document.nodes[containerId], editor.breakpoint);
	if (!layout || layout.source !== editor.breakpoint) {
		return { blocker: m.studio_layers_stacking_unavailable() };
	}
	const order = listContainerStack(session, containerId, layout);
	if (![anchorId, ...ids].every((id) => order.includes(id))) {
		return { blocker: m.studio_layers_stacking_unavailable() };
	}
	return { layout, order };
}

export function describeRestackBlocker(
	session: StudioSession,
	ids: readonly NodeId[],
	anchorId: NodeId
): string | undefined {
	const scope = readRestackScope(session, ids, anchorId);
	return 'blocker' in scope ? scope.blocker : undefined;
}

export function restackLayersInTree(
	session: StudioSession,
	ids: readonly NodeId[],
	anchorId: NodeId,
	placement: LayerPlacement
): boolean {
	const scope = readRestackScope(session, ids, anchorId);
	if ('blocker' in scope) {
		getLayerTreeState(session).announce(scope.blocker);
		return false;
	}
	const { editor } = session;
	const order = placeLayers(scope.order, new Set(ids), anchorId, placement);
	return editor.store.commit({
		label: m.studio_history_reorder_layers(),
		operations: restackLayers(editor.document, order, scope.layout)
	});
}

export function describeReadingMoveBlocker(
	session: StudioSession,
	ids: readonly NodeId[],
	target: ReadingTarget
): string | undefined {
	const plan = planReadingMove(session.editor.document, ids, target);
	return 'blocker' in plan ? plan.blocker : undefined;
}
