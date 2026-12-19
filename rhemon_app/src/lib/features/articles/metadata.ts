// SPDX-License-Identifier: AGPL-3.0-only

import { listKnownBlocks, toPlainText } from '#lib/features/documents/content.ts';
import { buildDocumentTree, listReadingOrder } from '#lib/features/documents/tree.ts';
import type { ArticleDocument } from '#lib/features/documents/types.ts';

const DESCRIPTION_LENGTH = 160;
const ELLIPSIS = '…';

export function describeArticle(document: ArticleDocument): string {
	const tree = buildDocumentTree(document);
	for (const id of listReadingOrder(document, tree)) {
		const node = document.nodes[id];
		if (node.type !== 'text') continue;
		for (const block of listKnownBlocks(node.blocks)) {
			if (block.type !== 'paragraph') continue;
			const text = toPlainText(block.content).replace(/\s+/g, ' ');
			if (text) return shortenDescription(text);
		}
	}
	return '';
}

export function shortenDescription(text: string): string {
	const characters = Array.from(text);
	if (characters.length <= DESCRIPTION_LENGTH) return text;
	const shortened = characters.slice(0, DESCRIPTION_LENGTH - 1).join('');
	const lastSpace = shortened.lastIndexOf(' ');
	const cut = lastSpace > 0 ? shortened.slice(0, lastSpace) : shortened;
	return `${cut.replace(/[\s.,;:]+$/, '')}${ELLIPSIS}`;
}
