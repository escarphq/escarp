// SPDX-License-Identifier: AGPL-3.0-only

import { m } from '#lib/paraglide/messages.js';
import { Schema, type MarkSpec, type NodeSpec } from 'prosemirror-model';
import { isMathInline, withoutUnknownMathFields } from '#lib/features/documents/formulas.ts';
import { generateUuidV7 } from '#lib/features/documents/ids.ts';
import type { MathInline } from '#lib/features/documents/types.ts';

export const SIMPLE_MARKS = ['strong', 'emphasis', 'code', 'subscript', 'superscript'] as const;

export type SimpleMarkName = (typeof SIMPLE_MARKS)[number];

const SIMPLE_MARK_TAGS: Readonly<Record<SimpleMarkName, readonly string[]>> = {
	strong: ['strong', 'b'],
	emphasis: ['em', 'i'],
	code: ['code'],
	subscript: ['sub'],
	superscript: ['sup']
};

const CLIPBOARD_ORIGIN = generateUuidV7();
const ORIGIN_ATTRIBUTE = 'data-studio-origin';
export const IDENTITY_ATTRIBUTE = 'data-studio-document';
const DATA_ATTRIBUTE = 'data-studio-data';
const LABEL_ATTRIBUTE = 'data-studio-label';
const KNOWN_MARK_TYPES: ReadonlySet<string> = new Set([...SIMPLE_MARKS, 'link']);

function isRecord(value: unknown): value is Record<string, unknown> {
	return typeof value === 'object' && value !== null && !Array.isArray(value);
}

function parseDataAttribute(element: HTMLElement): Record<string, unknown> | undefined {
	try {
		const data: unknown = JSON.parse(element.getAttribute(DATA_ATTRIBUTE) ?? '');
		return isRecord(data) ? data : undefined;
	} catch {
		return undefined;
	}
}

function comesFromThisStudio(element: HTMLElement): boolean {
	return element.getAttribute(ORIGIN_ATTRIBUTE) === CLIPBOARD_ORIGIN;
}

function readClipboardData(
	element: HTMLElement,
	accepts: (data: Record<string, unknown>) => boolean
): Record<string, unknown> | undefined {
	if (!comesFromThisStudio(element)) return undefined;
	const data = parseDataAttribute(element);
	return data && typeof data.type === 'string' && accepts(data) ? data : undefined;
}

function readMathData(element: HTMLElement): object | undefined {
	const data = parseDataAttribute(element);
	if (!data || !isMathInline(data)) return undefined;
	return comesFromThisStudio(element) ? data : withoutUnknownMathFields(data);
}

function isCitationData(data: Record<string, unknown>): boolean {
	return (
		data.type === 'citation' &&
		typeof data.id === 'string' &&
		Array.isArray(data.sources) &&
		data.sources.every((source) => typeof source === 'string')
	);
}

function isUnknownInlineData(data: Record<string, unknown>): boolean {
	return data.type !== 'text' && data.type !== 'citation' && data.type !== 'redaction';
}

function isUnknownMarkData(data: Record<string, unknown>): boolean {
	return !KNOWN_MARK_TYPES.has(data.type as string);
}

function clipboardAttributes(data: unknown): Record<string, string> {
	return { [ORIGIN_ATTRIBUTE]: CLIPBOARD_ORIGIN, [DATA_ATTRIBUTE]: JSON.stringify(data) };
}

function clipboardRule(
	tag: string,
	accepts: (data: Record<string, unknown>) => boolean,
	extraAttrs: (element: HTMLElement) => Record<string, unknown> = () => ({})
) {
	return {
		tag,
		priority: 60,
		getAttrs: (element: HTMLElement) => {
			const data = readClipboardData(element, accepts);
			return data ? { data, ...extraAttrs(element) } : false;
		}
	} as const;
}

function ignoreRule(tag: string) {
	return { tag, priority: 55, ignore: true } as const;
}

function simpleMark(name: SimpleMarkName): MarkSpec {
	const [tag, ...aliases] = SIMPLE_MARK_TAGS[name];
	return {
		attrs: { fields: { default: null } },
		parseDOM: [tag, ...aliases].map((alias) => ({ tag: alias })),
		toDOM: () => [tag, 0]
	};
}

const marks: Record<string, MarkSpec> = {
	...Object.fromEntries(SIMPLE_MARKS.map((name) => [name, simpleMark(name)])),
	link: {
		attrs: { href: {}, fields: { default: null } },
		inclusive: false,
		parseDOM: [
			{
				tag: 'a[href]',
				getAttrs: (element: HTMLElement) => ({ href: element.getAttribute('href') })
			}
		],
		toDOM: (mark) => [
			'a',
			{ href: mark.attrs.href as string, rel: 'noopener', 'data-studio-link': '' },
			0
		]
	},
	opaqueMark: {
		attrs: { data: {} },
		excludes: '',
		inclusive: false,
		parseDOM: [clipboardRule('span[data-studio-opaque-mark]', isUnknownMarkData)],
		toDOM: (mark) => [
			'span',
			{
				class: 'studio-opaque-mark',
				'data-studio-opaque-mark': '',
				...clipboardAttributes(mark.attrs.data)
			},
			0
		]
	},
	runFields: {
		attrs: { fields: {} },
		inclusive: false,
		toDOM: () => ['span', 0]
	}
};

const inlineNodes: Record<string, NodeSpec> = {
	text: { group: 'inline' },
	citation: {
		group: 'inline',
		inline: true,
		atom: true,
		selectable: true,
		attrs: { data: {}, label: { default: '' }, identity: { default: null } },
		parseDOM: [
			clipboardRule('sup[data-studio-citation]', isCitationData, (element) => ({
				label: element.getAttribute(LABEL_ATTRIBUTE) ?? '',
				identity: element.getAttribute(IDENTITY_ATTRIBUTE)
			})),
			ignoreRule('[data-studio-citation]')
		],
		toDOM: (node) => [
			'sup',
			{
				class: 'studio-citation',
				'data-studio-citation': '',
				[LABEL_ATTRIBUTE]: node.attrs.label as string,
				...clipboardAttributes(node.attrs.data)
			},
			`[${node.attrs.label || '?'}]`
		]
	},
	math: {
		group: 'inline',
		inline: true,
		atom: true,
		selectable: true,
		attrs: { data: {} },
		leafText: (node) => (node.attrs.data as MathInline).tex,
		parseDOM: [
			{
				tag: 'span[data-studio-math]',
				priority: 60,
				getAttrs: (element: HTMLElement) => {
					const data = readMathData(element);
					return data ? { data } : false;
				}
			},
			ignoreRule('[data-studio-math]')
		],
		toDOM: (node) => [
			'span',
			{ 'data-studio-math': '', ...clipboardAttributes(node.attrs.data) },
			(node.attrs.data as MathInline).tex
		]
	},
	redaction: {
		group: 'inline',
		inline: true,
		atom: true,
		selectable: true,
		parseDOM: [ignoreRule('[data-studio-redaction]')],
		toDOM: () => [
			'span',
			{ class: 'studio-redaction', 'data-studio-redaction': '' },
			m.studio_element_redacted()
		]
	},
	opaqueInline: {
		group: 'inline',
		inline: true,
		atom: true,
		selectable: true,
		attrs: { data: {} },
		parseDOM: [
			clipboardRule('span[data-studio-opaque-inline]', isUnknownInlineData),
			ignoreRule('[data-studio-opaque-inline]'),
			ignoreRule('[data-studio-opaque-block]')
		],
		toDOM: (node) => [
			'span',
			{
				class: 'studio-opaque-inline',
				title: m.studio_text_opaque_label(),
				'data-studio-opaque-inline': '',
				...clipboardAttributes(node.attrs.data)
			},
			'◆'
		]
	}
};

export const headingSchema = new Schema({
	nodes: {
		doc: { content: 'inline*' },
		...inlineNodes
	},
	marks
});

export const textSchema = new Schema({
	nodes: {
		doc: { content: 'block+' },
		paragraph: {
			group: 'block',
			content: 'inline*',
			attrs: { id: { default: null }, fields: { default: null } },
			parseDOM: [{ tag: 'p' }],
			toDOM: () => ['p', 0]
		},
		quote: {
			group: 'block',
			content: 'quoteText quoteAttribution',
			defining: true,
			attrs: { id: { default: null }, fields: { default: null } },
			parseDOM: [{ tag: 'figure[data-studio-quote]' }],
			toDOM: () => ['figure', { class: 'studio-quote', 'data-studio-quote': '' }, 0]
		},
		quoteText: {
			content: 'inline*',
			parseDOM: [{ tag: 'blockquote[data-studio-quote-text]' }],
			toDOM: () => ['blockquote', { 'data-studio-quote-text': '' }, 0]
		},
		quoteAttribution: {
			content: 'inline*',
			parseDOM: [{ tag: 'figcaption[data-studio-quote-attribution]' }],
			toDOM: () => [
				'figcaption',
				{
					'data-studio-quote-attribution': '',
					'data-placeholder': m.studio_text_quote_attribution()
				},
				0
			]
		},
		list: {
			group: 'block',
			content: 'listItem+',
			attrs: { id: { default: null }, ordered: { default: false }, fields: { default: null } },
			parseDOM: [
				{ tag: 'ul', getAttrs: () => ({ ordered: false }) },
				{ tag: 'ol', getAttrs: () => ({ ordered: true }) }
			],
			toDOM: (node) => [node.attrs.ordered ? 'ol' : 'ul', { class: 'studio-list' }, 0]
		},
		listItem: {
			content: 'inline*',
			defining: true,
			attrs: { id: { default: null }, fields: { default: null } },
			parseDOM: [{ tag: 'li' }],
			toDOM: () => ['li', 0]
		},
		opaqueBlock: {
			group: 'block',
			atom: true,
			selectable: true,
			attrs: { data: {} },
			parseDOM: [
				clipboardRule('div[data-studio-opaque-block]', () => true),
				ignoreRule('[data-studio-opaque-block]')
			],
			toDOM: (node) => [
				'div',
				{
					class: 'studio-opaque-block',
					'data-studio-opaque-block': '',
					...clipboardAttributes(node.attrs.data)
				},
				m.studio_text_opaque_label()
			]
		},
		...inlineNodes
	},
	marks
});
