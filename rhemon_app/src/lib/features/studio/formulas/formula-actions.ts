// SPDX-License-Identifier: AGPL-3.0-only

import { setNodeField, type Transaction } from '#lib/features/documents/operations.ts';
import type { ArticleDocument, NodeId } from '#lib/features/documents/types.ts';
import { m } from '#lib/paraglide/messages.js';

export interface FormulaStore {
	readonly document: ArticleDocument;
	commit: (transaction: Transaction, options?: { coalesceKey?: string }) => boolean;
}

const LINE_BREAKS = /\r\n?/g;
const FORBIDDEN_CHARACTERS = /[^\P{Cc}\n]/gu;

export function normalizeFormulaSource(text: string): string {
	return text.replace(LINE_BREAKS, '\n').replace(FORBIDDEN_CHARACTERS, ' ');
}

export function readFormulaSource(document: ArticleDocument, id: NodeId): string {
	const tex: unknown = Object.hasOwn(document.nodes, id) ? document.nodes[id].tex : undefined;
	return typeof tex === 'string' ? tex : '';
}

export function setFormulaSource(store: FormulaStore, id: NodeId, text: string): string {
	const tex = normalizeFormulaSource(text);
	if (tex !== readFormulaSource(store.document, id)) {
		store.commit(
			{ label: m.studio_history_change_formula(), operations: [setNodeField(id, 'tex', tex)] },
			{ coalesceKey: `formula-source:${id}` }
		);
	}
	return readFormulaSource(store.document, id);
}

export function setFormulaDescription(store: FormulaStore, id: NodeId, text: string) {
	const alt = text.trim() || undefined;
	store.commit({
		label: m.studio_history_change_formula_description(),
		operations: [setNodeField(id, 'alt', alt)]
	});
}
