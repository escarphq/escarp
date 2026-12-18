// SPDX-License-Identifier: AGPL-3.0-only

import { SvelteSet } from 'svelte/reactivity';
import type { NodeId } from '#lib/features/documents/types.ts';
import type { StudioSession } from '../../session/studio-session.svelte.ts';

export class LayerTreeState {
	readonly collapsed = new SvelteSet<NodeId>();
	query = $state('');
	anchorId = $state<NodeId | undefined>();
}

const states = new WeakMap<StudioSession, LayerTreeState>();

export function getLayerTreeState(session: StudioSession): LayerTreeState {
	let state = states.get(session);
	if (!state) {
		state = new LayerTreeState();
		states.set(session, state);
	}
	return state;
}
