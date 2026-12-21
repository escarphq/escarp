// SPDX-License-Identifier: AGPL-3.0-only

import { m } from '#lib/paraglide/messages.js';

export function isTitleMissing(title: string): boolean {
	return title.trim() === '';
}

export function displayArticleTitle(title: string): string {
	return isTitleMissing(title) ? m.article_untitled() : title;
}
