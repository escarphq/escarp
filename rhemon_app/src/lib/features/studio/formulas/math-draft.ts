// SPDX-License-Identifier: AGPL-3.0-only

import {
	NodeSelection,
	TextSelection,
	type EditorState,
	type Transaction
} from 'prosemirror-state';
import { collapseControlCharacters } from '#lib/features/documents/plain-text.ts';

export interface MathDraft {
	tex: string;
	alt: string;
}

export function findSelectedMath(state: EditorState): Record<string, unknown> | undefined {
	const { selection } = state;
	if (!(selection instanceof NodeSelection) || selection.node.type.name !== 'math')
		return undefined;
	return selection.node.attrs.data as Record<string, unknown>;
}

function readSelectedText(state: EditorState): string | undefined {
	const { from, to, $from, $to } = state.selection;
	if (!$from.sameParent($to)) return undefined;
	let onlyText = true;
	state.doc.nodesBetween(from, to, (node) => {
		if (node.isInline && !node.isText) onlyText = false;
	});
	return onlyText ? state.doc.textBetween(from, to) : undefined;
}

export function readMathDraft(state: EditorState): MathDraft | undefined {
	const existing = findSelectedMath(state);
	if (existing) {
		const alt = typeof existing.alt === 'string' ? existing.alt : '';
		return { tex: existing.tex as string, alt };
	}
	const tex = readSelectedText(state);
	return tex === undefined ? undefined : { tex, alt: '' };
}

export function collapseSelection(state: EditorState): Transaction {
	return state.tr.setSelection(TextSelection.near(state.selection.$to, -1));
}

export function applyMathDraft(state: EditorState, draft: MathDraft): Transaction | undefined {
	const existing = findSelectedMath(state);
	const tex = collapseControlCharacters(draft.tex).trim();
	const alt = collapseControlCharacters(draft.alt).trim() || undefined;
	if (tex === '') return existing ? state.tr.deleteSelection() : undefined;
	if (existing && existing.tex === tex && existing.alt === alt) return undefined;
	const data: Record<string, unknown> = { ...existing, type: 'math', tex, alt };
	if (alt === undefined) delete data.alt;
	return state.tr.replaceSelectionWith(state.schema.nodes.math.create({ data }), false);
}
