// SPDX-License-Identifier: AGPL-3.0-only

import { m } from '#lib/paraglide/messages.js';
import {
	listBlockContents,
	listKnownBlocks,
	toPlainText
} from '#lib/features/documents/content.ts';

export interface TextSummary {
	paragraphs: number;
	quotes: number;
	lists: number;
	words: number;
}

const WORD_PATTERN = /\S+/g;

function countWords(text: string): number {
	return text.match(WORD_PATTERN)?.length ?? 0;
}

export function summarizeTextBlocks(blocks: unknown): TextSummary {
	const summary = { paragraphs: 0, quotes: 0, lists: 0, words: 0 };
	for (const block of listKnownBlocks(blocks)) {
		if (block.type === 'paragraph') summary.paragraphs += 1;
		else if (block.type === 'quote') summary.quotes += 1;
		else summary.lists += 1;
		for (const content of listBlockContents(block)) {
			summary.words += countWords(toPlainText(content));
		}
	}
	return summary;
}

export function formatBlockCount(summary: TextSummary): string {
	const parts = [
		summary.paragraphs > 0 ? m.studio_text_paragraphs({ count: summary.paragraphs }) : '',
		summary.quotes > 0 ? m.studio_text_quotes({ count: summary.quotes }) : '',
		summary.lists > 0 ? m.studio_text_lists({ count: summary.lists }) : ''
	].filter(Boolean);
	return parts.length === 0 ? m.studio_text_no_blocks() : parts.join(', ');
}

export function formatWordCount(words: number): string {
	return m.studio_text_words({ count: words });
}
