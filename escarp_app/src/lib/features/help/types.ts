// SPDX-License-Identifier: AGPL-3.0-only

import type { ArticleDocument } from '#lib/features/documents/types.ts';
import type { HelpCategorySlug } from './categories.ts';

export interface HelpEntry {
	kind: 'article' | 'policy';
	slug: string;
	title: string;
	summary: string;
	category: HelpCategorySlug;
	draft: boolean;
}

export interface HelpDocument extends HelpEntry {
	updatedAt: string;
	document: ArticleDocument;
	related: HelpEntry[];
}

export interface HelpTopic {
	category: HelpCategorySlug;
	entries: HelpEntry[];
}
