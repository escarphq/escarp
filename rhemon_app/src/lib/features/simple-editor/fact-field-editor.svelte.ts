// SPDX-License-Identifier: AGPL-3.0-only

import { replaceFactPart, type FactPart } from '#lib/features/documents/facts.ts';
import { generateUuidV7 } from '#lib/features/documents/ids.ts';
import type { FactEntry, NodeId } from '#lib/features/documents/types.ts';
import type { CitationLabeler } from '#lib/features/studio/text/convert.ts';
import { TextEditor, type TextEditResult } from '#lib/features/studio/text/text-editor.svelte.ts';
import {
	describeDocumentLimitProblem,
	measureContentItemBudget
} from '#lib/features/studio/core/document-limits.ts';
import type { StudioSession } from '#lib/features/studio/session/studio-session.svelte.ts';

export type { FactPart };

export interface FactField {
	entryId: string;
	part: FactPart;
}

interface FactFieldOptions {
	mount: HTMLElement;
	nodeId: NodeId;
	field: FactField;
	labelCitation: CitationLabeler;
	onFinish: () => void;
}

export function readFactEntries(session: StudioSession, nodeId: NodeId): FactEntry[] {
	const { nodes } = session.editor.store.committedDocument;
	const node = Object.hasOwn(nodes, nodeId) ? nodes[nodeId] : undefined;
	return node?.type === 'facts' && Array.isArray(node.entries) ? (node.entries as FactEntry[]) : [];
}

export class FactFieldEditor extends TextEditor {
	readonly #readEntries: () => FactEntry[];
	readonly #field: FactField;

	constructor(
		session: StudioSession,
		{ mount, nodeId, field, labelCitation, onFinish }: FactFieldOptions
	) {
		const { document } = session.editor;
		const entry = readFactEntries(session, nodeId).find(({ id }) => id === field.entryId);
		super({
			mount,
			target: { kind: 'caption', content: entry?.[field.part] },
			labelCitation,
			createId: generateUuidV7,
			documentIdentities: () => session.listDocumentIdentities(),
			contentItemBudget: measureContentItemBudget(document, nodeId),
			onRefused: (problem) => {
				session.textNotice = describeDocumentLimitProblem(problem);
			},
			onChange: () => session.sync.changed(),
			onFinish
		});
		this.#readEntries = () => readFactEntries(session, nodeId);
		this.#field = field;
	}

	override read(): TextEditResult {
		const result = super.read();
		if (result.kind !== 'changed' || result.field !== 'caption') return result;
		const { entryId, part } = this.#field;
		const content = result.value ?? [];
		const value = replaceFactPart(this.#readEntries(), entryId, part, content);
		return { kind: 'changed', field: 'entries', value };
	}
}
