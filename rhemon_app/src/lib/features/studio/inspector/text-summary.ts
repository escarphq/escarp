// SPDX-License-Identifier: AGPL-3.0-only

import { listKnownBlocks, toPlainText } from '#lib/features/documents/content.ts';

export interface TextSummary {
	paragraphs: number;
	lists: number;
	words: number;
}

const WORD_PATTERN = /\S+/g;

function countWords(text: string): number {
	return text.match(WORD_PATTERN)?.length ?? 0;
}

function pluralize(count: number, singular: string, plural: string): string {
	return `${count} ${count === 1 ? singular : plural}`;
}

export function summarizeTextBlocks(blocks: unknown): TextSummary {
	const summary = { paragraphs: 0, lists: 0, words: 0 };
	for (const block of listKnownBlocks(blocks)) {
		if (block.type === 'paragraph') {
			summary.paragraphs += 1;
			summary.words += countWords(toPlainText(block.content));
		} else {
			summary.lists += 1;
			for (const item of block.items) summary.words += countWords(toPlainText(item));
		}
	}
	return summary;
}

export function formatBlockCount(summary: TextSummary): string {
	const parts = [
		summary.paragraphs > 0 ? pluralize(summary.paragraphs, 'paragraph', 'paragraphs') : '',
		summary.lists > 0 ? pluralize(summary.lists, 'list', 'lists') : ''
	].filter(Boolean);
	return parts.length === 0 ? 'No blocks' : parts.join(', ');
}

export function formatWordCount(words: number): string {
	return pluralize(words, 'word', 'words');
}
