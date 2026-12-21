// SPDX-License-Identifier: AGPL-3.0-only

import { resolveArticlePath } from '#lib/features/articles/address.ts';
import { readArticleReference } from '#lib/features/articles/article-reference.ts';

const REFERENCE_PATTERN = /^[0-9]{4}-[0-9]{6,9}$/;

export function isCaseReference(value: string): boolean {
	return REFERENCE_PATTERN.test(value);
}

export function readExternalLink(address: string): string | null {
	try {
		const url = new URL(address);
		return url.protocol === 'https:' || url.protocol === 'http:' ? url.href : null;
	} catch {
		return null;
	}
}

export function findInstanceArticlePath(address: string, instanceOrigin: string) {
	const link = readExternalLink(address);
	if (link === null || new URL(link).origin !== instanceOrigin) return null;
	const reference = readArticleReference(link);
	if (reference === undefined) return null;
	const separator = reference.indexOf(':');
	return separator === -1
		? resolveArticlePath({ slug: reference })
		: resolveArticlePath({
				language: reference.slice(0, separator),
				slug: reference.slice(separator + 1)
			});
}

export function resolveArticleIdPath(articleId: string) {
	return resolveArticlePath({ slug: articleId });
}
