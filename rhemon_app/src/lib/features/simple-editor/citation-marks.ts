// SPDX-License-Identifier: AGPL-3.0-only

import { NodeSelection, type EditorState } from 'prosemirror-state';
import type { ArticleDocument, CitationInline, SourceId } from '#lib/features/documents/types.ts';
import type { CitationLabeler } from '#lib/features/studio/text/convert.ts';
import type { TextEditor } from '#lib/features/studio/text/text-editor.svelte.ts';
import { numberSources } from './sources.ts';

export const MAX_LOCATOR_LENGTH = 200;

const NUMBER_SEPARATOR = ', ';

export interface CitationChoice {
	sources: readonly SourceId[];
	locator: string;
}

export interface SelectedCitation {
	position: number;
	data: CitationInline;
}

export function createCitationLabeler(document: ArticleDocument): CitationLabeler {
	const numbers = numberSources(document);
	return (citation) => {
		const sources: unknown = citation.sources;
		if (!Array.isArray(sources)) return '';
		return sources
			.map((source) => numbers.get(source as SourceId))
			.filter((number) => number !== undefined)
			.join(NUMBER_SEPARATOR);
	};
}

export function findSelectedCitation(state: EditorState): SelectedCitation | undefined {
	const { selection } = state;
	if (!(selection instanceof NodeSelection) || selection.node.type.name !== 'citation') {
		return undefined;
	}
	return { position: selection.from, data: selection.node.attrs.data as CitationInline };
}

function describeCitation(
	previous: CitationInline | undefined,
	id: string,
	choice: CitationChoice
): CitationInline {
	const citation: CitationInline = {
		...previous,
		type: 'citation',
		id: previous?.id ?? id,
		sources: [...choice.sources]
	};
	const locator = choice.locator.trim();
	if (locator === '') delete citation.locator;
	else citation.locator = locator;
	return citation;
}

export function writeCitation(editor: TextEditor, createId: () => string, choice: CitationChoice) {
	const { state, schema, view } = editor;
	const selected = findSelectedCitation(state);
	const data = describeCitation(selected?.data, createId(), choice);
	const node = schema.nodes.citation.create({
		...(selected && state.doc.nodeAt(selected.position)?.attrs),
		data
	});
	const position = selected?.position ?? state.selection.to;
	const transaction = selected
		? state.tr.replaceWith(position, position + node.nodeSize, node)
		: state.tr.insert(position, node);
	view.dispatch(transaction.scrollIntoView());
}

export function removeSelectedCitation(editor: TextEditor) {
	const selected = findSelectedCitation(editor.state);
	if (selected) editor.view.dispatch(editor.state.tr.deleteSelection());
}

export function renumberCitations(editor: TextEditor, labelCitation: CitationLabeler) {
	const { state, view } = editor;
	const transaction = state.tr;
	state.doc.descendants((node, position) => {
		if (node.type.name !== 'citation') return;
		const label = labelCitation(node.attrs.data as Record<string, unknown>);
		if (label !== node.attrs.label) transaction.setNodeAttribute(position, 'label', label);
	});
	if (transaction.docChanged) view.dispatch(transaction.setMeta('addToHistory', false));
}
