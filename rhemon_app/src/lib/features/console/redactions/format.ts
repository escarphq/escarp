// SPDX-License-Identifier: AGPL-3.0-only

import { localizedDateTimeFormat } from '#lib/i18n/formatting.ts';
import { m } from '#lib/paraglide/messages.js';
import type { ArticleVersion } from './article-history.ts';

const EXCERPT_LENGTH = 280;
const versionTimeFormat = localizedDateTimeFormat({
	dateStyle: 'medium',
	timeStyle: 'short',
	timeZone: 'UTC'
});

export function formatVersionTime(timestamp: string): string {
	return `${versionTimeFormat().format(new Date(timestamp))} UTC`;
}

export function describeVersion(version: ArticleVersion, headRevisionId: string): string {
	const parts = [formatVersionTime(version.createdAt), version.author];
	if (version.id === headRevisionId) parts.push(m.console_redaction_version_current());
	return parts.filter(Boolean).join(' · ');
}

export function shortenText(text: string, length = EXCERPT_LENGTH): string {
	const characters = Array.from(text);
	return characters.length > length ? `${characters.slice(0, length).join('').trimEnd()} …` : text;
}
