// SPDX-License-Identifier: AGPL-3.0-only

import type { AddressChange, ArticleVersion } from '#lib/features/articles/api.ts';
import type { AddressChangeDetails, ChangeArticle } from './api.ts';

export function toAddressChangeText(
	details: AddressChangeDetails
): Omit<AddressChange, 'id' | 'kind' | 'changedBy' | 'createdAt'> {
	return {
		previousLanguage: details.previousLanguage,
		language: details.language,
		previousSlug: details.previousSlug,
		slug: details.slug,
		reason: details.reason,
		reasonRedacted: details.reasonRedacted || undefined,
		previousAddressRemoved: details.previousSlug === null || undefined,
		addressRemoved: details.slug === null || undefined
	};
}

export function toArticleVersion(article: ChangeArticle): ArticleVersion {
	const { id: articleId, language, slug, title } = article;
	return { articleId, language, slug, title };
}
