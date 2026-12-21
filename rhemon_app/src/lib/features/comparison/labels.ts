// SPDX-License-Identifier: AGPL-3.0-only

import { toPlainText } from '#lib/features/documents/content.ts';
import { listInlineContents } from '#lib/features/documents/element-contents.ts';
import type { KnownNodeType } from '#lib/features/documents/types.ts';
import { m } from '#lib/paraglide/messages.js';
import type { Change, ChangeAction, TextOperation } from './api.ts';
import { readSource, toDocumentNode } from './fragments.ts';

const ELEMENT_LABELS: Readonly<Record<KnownNodeType, () => string>> = {
	article: m.comparison_element_article,
	profile: m.comparison_element_article,
	section: m.comparison_element_section,
	group: m.comparison_element_group,
	heading: m.comparison_element_heading,
	text: m.comparison_element_text,
	figure: m.comparison_element_figure,
	facts: m.reader_key_facts,
	shape: m.comparison_element_shape,
	path: m.comparison_element_path,
	table: m.comparison_element_table,
	chart: m.comparison_element_chart,
	formula: m.comparison_element_formula,
	connector: m.comparison_element_connector,
	redacted: m.comparison_element_redacted
};

const ACTION_LABELS: Readonly<Record<ChangeAction, () => string>> = {
	added: m.comparison_action_added,
	removed: m.comparison_action_removed,
	changed: m.comparison_action_changed,
	moved: m.comparison_action_moved
};

const EXCERPT_LENGTH = 80;

export interface Excerpt {
	operation: TextOperation;
	text: string;
}

export function describeElement({ target, nodeType, section }: Change): string {
	if (target === 'source') return m.comparison_element_source();
	if (target === 'document') return m.comparison_element_article();
	if (nodeType === 'heading' && section === null) return m.comparison_element_title();
	return nodeType !== null && Object.hasOwn(ELEMENT_LABELS, nodeType)
		? ELEMENT_LABELS[nodeType as KnownNodeType]()
		: m.comparison_element_unknown();
}

export function describeAction({ aspect, action }: Change): string {
	if (aspect === 'presentation') return m.comparison_action_layout();
	if (aspect === 'unknown') return m.comparison_action_other();
	return ACTION_LABELS[action]();
}

export function describeSectionTitle(title: string): string {
	return title.trim() === '' ? m.comparison_section_untitled() : title;
}

export function listExcerpts(change: Change): Excerpt[] {
	if (change.text !== null) return listTextExcerpts(change);
	const text = change.target === 'source' ? readSourceTitle(change) : readNodeText(change);
	return text === '' ? [] : [{ operation: 'equal', text: shorten(text) }];
}

function listTextExcerpts({ text }: Change): Excerpt[] {
	const segments = text ?? [];
	const first = segments.findIndex(
		(segment) =>
			segment.operation !== 'equal' && segment.kind === 'text' && segment.text.trim() !== ''
	);
	if (first === -1) {
		const plain = segments.map((segment) => (segment.kind === 'text' ? segment.text : '')).join('');
		return plain.trim() === '' ? [] : [{ operation: 'equal', text: shorten(plain) }];
	}
	const excerpts: Excerpt[] = [];
	for (const segment of segments.slice(first, first + 2)) {
		if (segment.operation === 'equal' || segment.kind !== 'text') break;
		excerpts.push({ operation: segment.operation, text: shorten(segment.text) });
	}
	return excerpts;
}

function readSourceTitle({ before, after }: Change): string {
	const source = readSource(after ?? before);
	const title = source?.kind === 'citable' ? source.item.title : undefined;
	return typeof title === 'string' ? title : '';
}

function readNodeText({ before, after }: Change): string {
	const node = toDocumentNode(after ?? before);
	if (node === null) return '';
	return listInlineContents(node).map(toPlainText).find(Boolean) ?? '';
}

function shorten(text: string): string {
	const characters = [...text.trim()];
	return characters.length > EXCERPT_LENGTH
		? `${characters.slice(0, EXCERPT_LENGTH).join('').trimEnd()}…`
		: characters.join('');
}
