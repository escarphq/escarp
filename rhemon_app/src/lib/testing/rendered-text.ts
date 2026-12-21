// SPDX-License-Identifier: AGPL-3.0-only

const TEXT_BETWEEN_TAGS = /(?:^|>)([^<]+)/g;

export function readRenderedText(html: string, separator = ''): string {
	return Array.from(html.matchAll(TEXT_BETWEEN_TAGS), ([, text]) => text)
		.join(separator)
		.replaceAll(/\s+/g, ' ')
		.trim();
}
