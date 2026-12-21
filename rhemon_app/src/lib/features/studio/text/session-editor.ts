// SPDX-License-Identifier: AGPL-3.0-only

import { m } from '#lib/paraglide/messages.js';
import { numberCitedSources } from '#lib/features/documents/citations.ts';
import { hasCaptionField } from '#lib/features/documents/element-contents.ts';
import { readFactEntries, type FactPart } from '#lib/features/documents/facts.ts';
import { generateUuidV7 } from '#lib/features/documents/ids.ts';
import { listReadingOrder, type DocumentTree } from '#lib/features/documents/tree.ts';
import type { ArticleDocument, DocumentNode } from '#lib/features/documents/types.ts';
import type { TextEditRequest } from '../canvas/canvas-editor.svelte.ts';
import { describeDocumentLimitProblem, measureContentItemBudget } from '../core/document-limits.ts';
import type { StudioSession } from '../session/studio-session.svelte.ts';
import { findTableCell, isTableNode } from '../table/table-model.ts';
import type { CitationLabeler } from './convert.ts';
import { TextEditor, type TextEditorOptions, type TextEditTarget } from './text-editor.svelte.ts';

export const TEXT_EDITOR_CLASS = 'studio-text-editor';

const FACT_LABELS: Readonly<Record<FactPart, () => string>> = {
	label: m.studio_facts_label,
	value: m.studio_facts_value
};

const TARGET_LABELS: Readonly<Record<Exclude<TextEditTarget['kind'], 'fact'>, string>> = {
	get heading() {
		return m.studio_text_target_heading();
	},
	get text() {
		return m.studio_element_text();
	},
	get caption() {
		return m.studio_text_target_caption();
	},
	get cell() {
		return m.studio_text_target_cell();
	}
};

function readFactTarget(
	node: DocumentNode | undefined,
	elementId: string,
	part: FactPart
): TextEditTarget | undefined {
	const entry = readFactEntries(node).find(({ id }) => id === elementId);
	return entry && { kind: 'fact', part, content: entry[part] };
}

function readTarget(
	node: DocumentNode | undefined,
	{ elementId, part }: TextEditRequest
): TextEditTarget | undefined {
	if (elementId !== undefined) {
		if (part !== undefined) return readFactTarget(node, elementId, part);
		const cell = isTableNode(node) ? findTableCell(node, elementId) : undefined;
		return cell && { kind: 'cell', content: cell.content };
	}
	switch (node?.type) {
		case 'heading':
			return { kind: 'heading', content: node.content };
		case 'text':
			return { kind: 'text', blocks: node.blocks };
		default:
			return node && hasCaptionField(node) ? { kind: 'caption', content: node.caption } : undefined;
	}
}

export function labelCitations(document: ArticleDocument, tree: DocumentTree): CitationLabeler {
	const numbers = numberCitedSources(document, listReadingOrder(document, tree));
	return (citation) => {
		const sources = Array.isArray(citation.sources) ? citation.sources : [];
		return sources
			.map((source) => numbers.get(source as string))
			.filter((number) => number !== undefined)
			.join(', ');
	};
}

export function openTextEditor(
	session: StudioSession,
	request: TextEditRequest,
	mount: HTMLElement,
	returnFocus: () => void,
	options: Pick<TextEditorOptions, 'keys' | 'onPaste' | 'onEditCitation'> = {}
): TextEditor | undefined {
	const { editor } = session;
	const target = readTarget(editor.document.nodes[request.id], request);
	if (!target) return undefined;
	mount.spellcheck = true;
	mount.setAttribute('role', 'textbox');
	mount.setAttribute('aria-multiline', String(target.kind === 'text'));
	mount.setAttribute(
		'aria-label',
		target.kind === 'fact' ? FACT_LABELS[target.part]() : TARGET_LABELS[target.kind]
	);
	const textEditor = new TextEditor({
		...options,
		mount,
		target,
		labelCitation: labelCitations(editor.document, editor.tree),
		createId: generateUuidV7,
		documentIdentities: () => session.listDocumentIdentities(),
		contentItemBudget: measureContentItemBudget(editor.document, request.id),
		onRefused: (problem) => {
			session.textNotice = describeDocumentLimitProblem(problem);
		},
		onChange: () => session.sync.changed(),
		onFinish: () => {
			session.finishTextEdit();
			returnFocus();
		}
	});
	session.attachTextEditor(textEditor);
	if (request.caret === undefined) {
		textEditor.focusAt(
			target.kind === 'caption' || target.kind === 'fact' ? undefined : request.point
		);
	} else {
		textEditor.placeCaret(request.caret);
	}
	return textEditor;
}

export function finishWhenFocusLeaves(
	session: StudioSession,
	contains: (target: Node) => boolean
): (event: FocusEvent) => void {
	const isInside = (target: EventTarget | null) => target instanceof Node && contains(target);
	return (event) => {
		if (isInside(event.relatedTarget)) return;
		queueMicrotask(() => {
			if (session.sources.holdsTextEdit) return;
			if (document.hasFocus() && !isInside(document.activeElement)) session.finishTextEdit();
		});
	};
}
