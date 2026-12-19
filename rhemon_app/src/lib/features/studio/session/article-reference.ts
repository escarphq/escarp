// SPDX-License-Identifier: AGPL-3.0-only

const ARTICLE_PATH = /^\/(?:articles|studio)\/([^/?#]+)/;

function readPath(input: string): string | undefined {
	if (input.startsWith('/')) return input;
	try {
		return new URL(input).pathname;
	} catch {
		return undefined;
	}
}

export function readArticleReference(input: string): string | undefined {
	const trimmed = input.trim();
	if (trimmed === '') return undefined;
	const path = readPath(trimmed);
	if (path !== undefined) {
		const segment = ARTICLE_PATH.exec(path)?.[1];
		return segment === undefined ? undefined : decodeURIComponent(segment);
	}
	return /[\s/?#]/.test(trimmed) ? undefined : trimmed;
}
