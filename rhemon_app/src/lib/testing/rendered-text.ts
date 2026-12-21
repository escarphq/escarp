// SPDX-License-Identifier: AGPL-3.0-only

const TEXT_BETWEEN_TAGS = /(?:^|>)([^<]+)/g;
const COMMENT_START = '!--';
const COMMENT_END = '-->';

export function readRenderedMarkup(html: string): string {
	const [leadingText, ...parts] = html.split('<');
	const kept = parts.map((part) =>
		part.startsWith(COMMENT_START)
			? part.slice(part.indexOf(COMMENT_END) + COMMENT_END.length)
			: `<${part}`
	);
	return [leadingText, ...kept].join('');
}

export function readRenderedText(html: string, separator = ''): string {
	return Array.from(html.matchAll(TEXT_BETWEEN_TAGS), ([, text]) => text)
		.join(separator)
		.replaceAll(/\s+/g, ' ')
		.trim();
}
