// SPDX-License-Identifier: AGPL-3.0-only

import { listKnownInlines } from '#lib/features/documents/content.ts';
import { listInlineContents } from '#lib/features/documents/element-contents.ts';
import type { ArticleDocument, DocumentNode } from '#lib/features/documents/types.ts';
import { createFormulaKey } from './formula-cache.ts';
import {
	countMathElements,
	type FormulaDisplay,
	type FormulaResolver,
	type RenderedFormula
} from './math-tree.ts';
import type { FormulaResult } from './render-formula.ts';

export type DocumentFormulas = ReadonlyMap<string, RenderedFormula>;

export type ExaminedFormulas = ReadonlyMap<string, FormulaResult | undefined>;

interface Formula {
	tex: string;
	display: FormulaDisplay;
}

export interface FormulaUse extends Formula {
	count: number;
}

type FormulaRenderer = (
	tex: string,
	display: FormulaDisplay,
	deadline: number
) => FormulaResult | undefined | Promise<FormulaResult | undefined>;

export const NO_FORMULAS: ExaminedFormulas = new Map();

const MAX_RENDERED_FORMULAS = 3000;
const MAX_RENDERED_SOURCE_LENGTH = 60_000;
const MAX_RENDERED_ELEMENTS = 50_000;
const MAX_RENDER_MS = 3000;
const MAX_TURN_MS = 20;

const nodeFormulas = new WeakMap<DocumentNode, Formula[]>();

function listNodeFormulas(node: DocumentNode): Formula[] {
	const known = nodeFormulas.get(node);
	if (known) return known;
	const formulas = findNodeFormulas(node);
	nodeFormulas.set(node, formulas);
	return formulas;
}

function findNodeFormulas(node: DocumentNode): Formula[] {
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
		const key = createFormulaKey(tex, display);
		const use = uses.get(key);
		if (use) use.count += 1;
		else uses.set(key, { tex, display, count: 1 });
	}
	return [...uses.values()];
}

function yieldToOtherWork(): Promise<void> {
	return new Promise((resolve) => setTimeout(resolve));
}

async function loadRenderer(): Promise<FormulaRenderer> {
	if (import.meta.env.SSR) return (await import('./formula-thread.ts')).renderInThread;
	return (await import('./cached-rendering.ts')).renderCachedFormula;
}

export async function examineDocumentFormulas(
	document: ArticleDocument,
	signal?: AbortSignal
): Promise<ExaminedFormulas> {
	const uses = listFormulaUses(document);
	if (uses.length === 0) return NO_FORMULAS;
	const render = await loadRenderer().catch(() => undefined);
	if (!render) return NO_FORMULAS;
	const examined = new Map<string, FormulaResult | undefined>(
		uses.map(({ tex, display }) => [createFormulaKey(tex, display), undefined])
	);
	const deadline = performance.now() + MAX_RENDER_MS;
	let turnEnd = performance.now() + MAX_TURN_MS;
	let remainingSource = MAX_RENDERED_SOURCE_LENGTH;
	let remainingElements = MAX_RENDERED_ELEMENTS;
	for (const { tex, display, count } of uses.slice(0, MAX_RENDERED_FORMULAS)) {
		if (performance.now() >= turnEnd) {
			await yieldToOtherWork();
			turnEnd = performance.now() + MAX_TURN_MS;
		}
		if (signal?.aborted || performance.now() >= deadline || remainingElements <= 0) break;
		if (tex.length > remainingSource) continue;
		remainingSource -= tex.length;
		const result = await render(tex, display, deadline);
		if (!result) break;
		const elements = result.formula ? countMathElements(result.formula.children) : tex.length;
		const shownElements = result.formula ? elements * count : 0;
		const isAffordable = shownElements <= remainingElements;
		remainingElements -= isAffordable ? Math.max(shownElements, elements) : elements;
		if (isAffordable) examined.set(createFormulaKey(tex, display), result);
	}
	return examined;
}

export async function renderDocumentFormulas(document: ArticleDocument): Promise<DocumentFormulas> {
	const rendered = new Map<string, RenderedFormula>();
	for (const [key, result] of await examineDocumentFormulas(document)) {
		if (result?.formula) rendered.set(key, result.formula);
	}
	return rendered;
}

export function createFormulaResolver(formulas: DocumentFormulas): FormulaResolver {
	return (tex, display) => formulas.get(createFormulaKey(tex, display));
}
