// SPDX-License-Identifier: AGPL-3.0-only

import type { ArticleDocument } from '#lib/features/documents/types.ts';

const JSON_INDENT = 2;

export function downloadDocument(document: ArticleDocument, name: string) {
	const blob = new Blob([JSON.stringify(document, null, JSON_INDENT)], {
		type: 'application/json'
	});
	const url = URL.createObjectURL(blob);
	const link = globalThis.document.createElement('a');
	link.href = url;
	link.download = `${name}.json`;
	link.click();
	URL.revokeObjectURL(url);
}
