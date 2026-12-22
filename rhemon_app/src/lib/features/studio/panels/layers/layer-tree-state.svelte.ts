// SPDX-License-Identifier: AGPL-3.0-only

import { SvelteSet } from 'svelte/reactivity';
import type { ArticleDocument, NodeId } from '#lib/features/documents/types.ts';
import type { CanvasEditor } from '../../canvas/canvas-editor.svelte.ts';
import { storeLayerView, type LayerView } from '../../session/studio-preferences.ts';
import type { StudioSession } from '../../session/studio-session.svelte.ts';

interface LayerNotice {
	text: string;
	document: ArticleDocument;
	selection: readonly NodeId[];
}

export class LayerTreeState {
	readonly collapsed = new SvelteSet<NodeId>();
	query = $state('');
	anchorId = $state<NodeId | undefined>();
	view = $state<LayerView>('reading');
	renamingId = $state<NodeId | undefined>();
	readonly #editor: CanvasEditor;
	#notice = $state.raw<LayerNotice | undefined>();

	constructor(editor: CanvasEditor) {
		this.#editor = editor;
	}

	get notice(): string | undefined {
		const { store, selection } = this.#editor;
		const notice = this.#notice;
		const current =
			notice?.document === store.committedDocument && notice.selection === selection.ids;
		return current ? notice.text : undefined;
	}

	announce(text: string) {
		const { store, selection } = this.#editor;
		this.#notice = { text, document: store.committedDocument, selection: selection.ids };
	}

	setView(view: LayerView) {
		this.view = view;
		storeLayerView(view);
	}
}

const states = new WeakMap<StudioSession, LayerTreeState>();

export function getLayerTreeState(session: StudioSession): LayerTreeState {
	let state = states.get(session);
	if (!state) {
		state = new LayerTreeState(session.editor);
		states.set(session, state);
	}
	return state;
}
