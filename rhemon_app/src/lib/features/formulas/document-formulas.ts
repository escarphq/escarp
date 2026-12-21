// SPDX-License-Identifier: AGPL-3.0-only

import { listKnownInlines } from '#lib/features/documents/content.ts';
import { listInlineContents } from '#lib/features/documents/element-contents.ts';
import type { ArticleDocument, DocumentNode } from '#lib/features/documents/types.ts';
import {
	countMathElements,
	type FormulaDisplay,
	type FormulaResolver,
	type RenderedFormula
} from './math-tree.ts';

export type DocumentFormulas = ReadonlyMap<string, RenderedFormula>;

export interface FormulaUse {
	tex: string;
	display: FormulaDisplay;
	count: number;
}

const MAX_RENDERED_FORMULAS = 3000;
const MAX_RENDERED_SOURCE_LENGTH = 60_000;
const MAX_RENDERED_ELEMENTS = 100_000;
const SOURCE_LENGTH_PER_TURN = 5000;

function createKey(tex: string, display: FormulaDisplay): string {
	return `${display}:${tex}`;
}

function listNodeFormulas(node: DocumentNode): Omit<FormulaUse, 'count'>[] {
	const inline = listInlineContents(node)
		.flatMap(listKnownInlines)
		.flatMap((item) =>
			item.type === 'math' ? [{ tex: item.tex, display: 'inline' as const }] : []
		);
	const isBlock = node.type === 'formula' && typeof node.tex === 'string' && node.tex.trim() !== '';
	return isBlock ? [{ tex: node.tex as string, display: 'block' }, ...inline] : inline;
}

export function listFormulaUses(document: ArticleDocument): FormulaUse[] {
	const uses = new Map<string, FormulaUse>();
	for (const { tex, display } of Object.values(document.nodes).flatMap(listNodeFormulas)) {
		const key = createKey(tex, display);
		const use = uses.get(key);
		if (use) use.count += 1;
		else uses.set(key, { tex, display, count: 1 });
	}
	return [...uses.values()];
}

function yieldToOtherWork(): Promise<void> {
	return new Promise((resolve) => setTimeout(resolve));
}

export async function renderDocumentFormulas(document: ArticleDocument): Promise<DocumentFormulas> {
	const rendered = new Map<string, RenderedFormula>();
	const uses = listFormulaUses(document).slice(0, MAX_RENDERED_FORMULAS);
	if (uses.length === 0) return rendered;
	const renderer = await import('./formula-cache.ts').catch(() => undefined);
	if (!renderer) return rendered;
	let remainingSource = MAX_RENDERED_SOURCE_LENGTH;
	let remainingElements = MAX_RENDERED_ELEMENTS;
	let remainingInTurn = SOURCE_LENGTH_PER_TURN;
	for (const { tex, display, count } of uses) {
		if (tex.length > remainingSource) continue;
		if (remainingInTurn <= 0) {
			await yieldToOtherWork();
			remainingInTurn = SOURCE_LENGTH_PER_TURN;
		}
		remainingSource -= tex.length;
		remainingInTurn -= tex.length;
		const { formula } = renderer.renderCachedFormula(tex, display);
		if (!formula) continue;
		const elements = countMathElements(formula.children) * count;
		if (elements > remainingElements) continue;
		remainingElements -= elements;
		rendered.set(createKey(tex, display), formula);
	}
	return rendered;
}

export function createFormulaResolver(formulas: DocumentFormulas): FormulaResolver {
	return (tex, display) => formulas.get(createKey(tex, display));
}
