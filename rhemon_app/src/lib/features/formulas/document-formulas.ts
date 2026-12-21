// SPDX-License-Identifier: AGPL-3.0-only

import { listKnownInlines } from '#lib/features/documents/content.ts';
import { listInlineContents } from '#lib/features/documents/element-contents.ts';
import type { ArticleDocument, DocumentNode } from '#lib/features/documents/types.ts';
import { createFormulaKey } from './formula-cache.ts';
import type { FormulaRenderer } from './formula-renderer.ts';
import {
	countMathElements,
	type FormulaDisplay,
	type FormulaResolver,
	type RenderedFormula
} from './math-tree.ts';
import type { FormulaResult } from './render-formula.ts';

export type DocumentFormulas = ReadonlyMap<string, RenderedFormula>;

export type ExaminedFormulas = ReadonlyMap<string, FormulaResult | undefined>;

export interface Formula {
	tex: string;
	display: FormulaDisplay;
}

export interface FormulaUse extends Formula {
	count: number;
}

export const NO_FORMULAS: ExaminedFormulas = new Map();

const MAX_RENDERED_FORMULAS = 3000;
const MAX_RENDERED_SOURCE_LENGTH = 60_000;
const MAX_RENDERED_ELEMENTS = 50_000;

const nodeFormulas = new WeakMap<DocumentNode, Formula[]>();

export function listNodeFormulas(node: DocumentNode): Formula[] {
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

async function loadRenderer(): Promise<FormulaRenderer> {
	return import.meta.env.SSR
		? (await import('./server-renderer.ts')).formulaRenderer
		: (await import('./browser-renderer.ts')).formulaRenderer;
}

function planRendering(uses: FormulaUse[]): FormulaUse[] {
	let remainingSource = MAX_RENDERED_SOURCE_LENGTH;
	return uses.slice(0, MAX_RENDERED_FORMULAS).filter(({ tex }) => {
		if (tex.length > remainingSource) return false;
		remainingSource -= tex.length;
		return true;
	});
}

async function identifyFormulas(uses: FormulaUse[]): Promise<string | undefined> {
	const subtle = globalThis.crypto?.subtle;
	if (!subtle) return undefined;
	const keys = uses.map(({ tex, display }) => createFormulaKey(tex, display)).sort();
	const digest = await subtle.digest('SHA-256', new TextEncoder().encode(JSON.stringify(keys)));
	return Array.from(new Uint8Array(digest), (byte) => byte.toString(16).padStart(2, '0')).join('');
}

async function prepareRenderer(): Promise<FormulaRenderer | undefined> {
	const renderer = await loadRenderer().catch(() => undefined);
	return (await renderer?.prepare()) ? renderer : undefined;
}

export async function examineDocumentFormulas(
	document: ArticleDocument,
	signal?: AbortSignal
): Promise<ExaminedFormulas> {
	const uses = listFormulaUses(document);
	if (uses.length === 0) return NO_FORMULAS;
	const renderer = await prepareRenderer();
	if (!renderer) return NO_FORMULAS;
	const examined = new Map<string, FormulaResult | undefined>(
		uses.map(({ tex, display }) => [createFormulaKey(tex, display), undefined])
	);
	const planned = planRendering(uses);
	const budget = renderer.createBudget(signal, await identifyFormulas(planned));
	let remainingElements = MAX_RENDERED_ELEMENTS;
	for (const { tex, display, count } of planned) {
		if (signal?.aborted || remainingElements <= 0) break;
		const result = await renderer.render(tex, display, budget);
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

export async function renderSingleFormula(
	{ tex, display }: Formula,
	signal: AbortSignal
): Promise<FormulaResult | undefined> {
	const renderer = await prepareRenderer();
	return renderer?.render(tex, display, renderer.createBudget(signal));
}
