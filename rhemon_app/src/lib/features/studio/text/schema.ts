// SPDX-License-Identifier: AGPL-3.0-only

import { Schema, type MarkSpec, type NodeSpec } from 'prosemirror-model';

export const SIMPLE_MARKS = ['strong', 'emphasis', 'code', 'subscript', 'superscript'] as const;

export type SimpleMarkName = (typeof SIMPLE_MARKS)[number];

const SIMPLE_MARK_TAGS: Readonly<Record<SimpleMarkName, readonly string[]>> = {
	strong: ['strong', 'b'],
	emphasis: ['em', 'i'],
	code: ['code'],
	subscript: ['sub'],
	superscript: ['sup']
};

const OPAQUE_LABEL = 'Unknown content, kept unchanged';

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
		toDOM: () => ['span', { class: 'studio-opaque-mark' }, 0]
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
		attrs: { data: {}, label: { default: '' } },
		toDOM: (node) => ['sup', { class: 'studio-citation' }, `[${node.attrs.label || '?'}]`]
	},
	opaqueInline: {
		group: 'inline',
		inline: true,
		atom: true,
		selectable: true,
		attrs: { data: {} },
		toDOM: () => ['span', { class: 'studio-opaque-inline', title: OPAQUE_LABEL }, '◆']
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
			toDOM: () => ['div', { class: 'studio-opaque-block' }, OPAQUE_LABEL]
		},
		...inlineNodes
	},
	marks
});
