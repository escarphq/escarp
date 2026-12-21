// SPDX-License-Identifier: AGPL-3.0-only

import { UnrenderableFormulaError } from './formula-problem.ts';
import type { MathElement, MathTree } from './math-tree.ts';
import { checkMathAttribute, formatMathStyle } from './math-values.ts';

const MAX_ELEMENTS = 20_000;
const MAX_DEPTH = 100;

const TAGS: ReadonlySet<string> = new Set([
	'menclose',
	'mfrac',
	'mi',
	'mmultiscripts',
	'mn',
	'mo',
	'mover',
	'mpadded',
	'mphantom',
	'mprescripts',
	'mroot',
	'mrow',
	'ms',
	'mspace',
	'msqrt',
	'mstyle',
	'msub',
	'msubsup',
	'msup',
	'mtable',
	'mtd',
	'mtext',
	'mtr',
	'munder',
	'munderover',
	'none'
]);

const TOKEN_TAGS: ReadonlySet<string> = new Set(['mi', 'mn', 'mo', 'ms', 'mtext']);
const SHARED_ATTRIBUTES: ReadonlySet<string> = new Set([
	'class',
	'displaystyle',
	'mathbackground',
	'mathcolor',
	'mathsize',
	'scriptlevel',
	'style'
]);

const NOTATIONS: ReadonlySet<string> = new Set([
	'updiagonalstrike',
	'downdiagonalstrike',
	'updiagonalstrike downdiagonalstrike',
	'horizontalstrike',
	'box'
]);

const CLASSES: ReadonlyMap<string, string> = new Map([
	['tml-left', 'math-left'],
	['tml-right', 'math-right'],
	['tml-jot', 'math-spacious'],
	['tml-small', 'math-dense'],
	['tml-overline', 'math-overline'],
	['tml-underline', 'math-underline'],
	['tml-prime', 'math-prime']
]);

const STRIKE_CLASS = 'tml-cancel';
const EQUATION_NUMBER_CLASS = 'tml-eqn';
const RULE_TAG = 'mspace';
const DEFAULT_RULE_COLOR = 'black';
const HIDDEN_CHARACTERS = /[\p{Cc}\u202a-\u202e\u2066-\u2069]/gu;

function isRecord(value: unknown): value is Record<string, unknown> {
	return typeof value === 'object' && value !== null;
}

function hasClass(node: Record<string, unknown>, name: string): boolean {
	return Array.isArray(node.classes) && node.classes.includes(name);
}

function readClasses(node: Record<string, unknown>): string[] {
	if (!Array.isArray(node.classes)) return [];
	return node.classes.flatMap((name: string) => CLASSES.get(name) ?? []);
}

function readAttributes(tag: string, node: Record<string, unknown>): Record<string, string> {
	const attributes: Record<string, string> = {};
	for (const [name, value] of Object.entries(isRecord(node.attributes) ? node.attributes : {})) {
		if (tag === 'menclose' && name === 'notation') {
			if (!NOTATIONS.has(String(value)))
				throw new UnrenderableFormulaError({ code: 'unsupported' });
			attributes.notation = String(value);
			continue;
		}
		const checked = checkMathAttribute(name, value);
		if (checked === undefined) continue;
		const isPlainRule =
			tag === RULE_TAG && name === 'mathbackground' && value === DEFAULT_RULE_COLOR;
		attributes[name] = isPlainRule ? 'currentcolor' : checked;
	}
	const style = isRecord(node.style) ? formatMathStyle(node.style) : '';
	const classes = [
		...readClasses(node),
		...(tag === 'mtable' && isRecord(node.style) && node.style.width === '100%'
			? ['math-full']
			: [])
	];
	if (classes.length > 0) attributes.class = classes.join(' ');
	if (style !== '') attributes.style = style;
	return attributes;
}

function createElement(
	tag: string,
	attributes: Record<string, string>,
	children: MathTree[]
): MathElement {
	const holdsElements = children.some((child) => typeof child !== 'string');
	if (!TOKEN_TAGS.has(tag) || !holdsElements) return { tag, attributes, children };
	return {
		tag: 'mrow',
		attributes: Object.fromEntries(
			Object.entries(attributes).filter(([name]) => SHARED_ATTRIBUTES.has(name))
		),
		children: children.map((child) =>
			typeof child === 'string' ? { tag, attributes: {}, children: [child] } : child
		)
	};
}

class MathConverter {
	#elements = 0;

	convertAll(nodes: unknown, depth: number): MathTree[] {
		return Array.isArray(nodes) ? nodes.flatMap((node) => this.#convert(node, depth)) : [];
	}

	#convert(node: unknown, depth: number): MathTree[] {
		if (!isRecord(node)) throw new UnrenderableFormulaError({ code: 'unsupported' });
		if (typeof node.text === 'string') {
			const text = node.text.replace(HIDDEN_CHARACTERS, '');
			return text === '' ? [] : [text];
		}
		if (typeof node.type === 'string') return this.#convertElement(node.type, node, depth);
		const isFragment = Array.isArray(node.children) && node.attributes === undefined;
		if (isFragment && node.href === undefined) return this.convertAll(node.children, depth);
		if (hasClass(node, EQUATION_NUMBER_CLASS)) return [];
		throw new UnrenderableFormulaError({ code: 'unsupported' });
	}

	#convertElement(tag: string, node: Record<string, unknown>, depth: number): MathElement[] {
		if (!TAGS.has(tag)) throw new UnrenderableFormulaError({ code: 'unsupported' });
		if (hasClass(node, STRIKE_CLASS)) return [];
		this.#elements += 1;
		if (this.#elements > MAX_ELEMENTS || depth > MAX_DEPTH) {
			throw new UnrenderableFormulaError({ code: 'tooComplex' });
		}
		const attributes = readAttributes(tag, node);
		return [createElement(tag, attributes, this.convertAll(node.children, depth + 1))];
	}
}

export function convertMathChildren(root: unknown): MathTree[] {
	if (!isRecord(root) || root.type !== 'math') {
		throw new UnrenderableFormulaError({ code: 'unsupported' });
	}
	return new MathConverter().convertAll(root.children, 1);
}
