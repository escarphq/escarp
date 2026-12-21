// SPDX-License-Identifier: AGPL-3.0-only

import { tick } from 'svelte';
import type { NodeId } from '#lib/features/documents/types.ts';
import { revealNodes } from '../canvas/view/framing.ts';
import type { StudioSession } from '../session/studio-session.svelte.ts';

export async function showNode(session: StudioSession, nodeId: NodeId) {
	if (session.revealNode) {
		session.revealNode(nodeId);
		return;
	}
	const { editor } = session;
	if (nodeId === editor.tree.root) {
		editor.selection.clear();
		session.panels.inspectorOpen = true;
		session.panels.inspectorTab = 'design';
		return;
	}
	editor.selection.replace([nodeId]);
	await tick();
	requestAnimationFrame(() => {
		if (revealNodes(editor, [nodeId])) return;
		session.panels.leftOpen = true;
		session.panels.leftTab = 'layers';
	});
}
