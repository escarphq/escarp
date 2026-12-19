// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { numberCitedSources } from './citations.ts';
import { toPlainText } from './content.ts';
import { findSectionHeading } from './headings.ts';
import { buildDocumentTree, listReadingOrder } from './tree.ts';
import type { ArticleDocument, NodeId, SourceId } from './types.ts';

interface DocumentContract {
	title: string;
	readingOrder: NodeId[];
	citedSources: SourceId[];
}

const CONTRACT_SUFFIX = '.contract.json';

const fixtures = import.meta.glob<ArticleDocument>(
	['/src/lib/fixtures/documents/*.json', '!/src/lib/fixtures/documents/*.contract.json'],
	{ eager: true, import: 'default' }
);
const contracts = import.meta.glob<DocumentContract>(
	'/src/lib/fixtures/documents/*.contract.json',
	{ eager: true, import: 'default' }
);

const fixturePaths = Object.keys(fixtures).sort();

function findContract(fixturePath: string): DocumentContract | undefined {
	return contracts[fixturePath.replace(/\.json$/, CONTRACT_SUFFIX)];
}

describe('reader fixture contracts', () => {
	it('finds fixtures that each have a contract', () => {
		expect(fixturePaths.length).toBeGreaterThan(0);
		for (const fixturePath of fixturePaths) {
			expect(findContract(fixturePath), fixturePath).toBeDefined();
		}
	});

	it.each(fixturePaths)('derives the contract values of %s', (fixturePath) => {
		const document = fixtures[fixturePath];
		const contract = findContract(fixturePath);
		const tree = buildDocumentTree(document);
		const readingOrder = listReadingOrder(document, tree);
		const titleId =
			tree.root === undefined ? undefined : findSectionHeading(document, tree, tree.root);

		expect(titleId && toPlainText(document.nodes[titleId].content)).toBe(contract?.title);
		expect(readingOrder).toEqual(contract?.readingOrder);
		expect([...numberCitedSources(document, readingOrder).keys()]).toEqual(contract?.citedSources);
	});
});
