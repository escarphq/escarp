// SPDX-License-Identifier: AGPL-3.0-only

import { mount, unmount } from 'svelte';
import type { Node as EditorNode } from 'prosemirror-model';
import type { NodeView } from 'prosemirror-view';
import InlineFormula from './InlineFormula.svelte';

export class MathNodeView implements NodeView {
	readonly dom = document.createElement('span');
	readonly #content: Record<string, unknown>;

	constructor(node: EditorNode) {
		const { tex, alt } = node.attrs.data as { tex: string; alt?: string };
		this.dom.className = 'studio-math';
		this.#content = mount(InlineFormula, { target: this.dom, props: { tex, alt } });
	}

	ignoreMutation(): boolean {
		return true;
	}

	destroy() {
		void unmount(this.#content);
	}
}
