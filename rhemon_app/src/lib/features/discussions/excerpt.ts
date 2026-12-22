// SPDX-License-Identifier: AGPL-3.0-only

export function shortenText(text: string, maxCharacters: number): string {
	const plain = text.replace(/\s+/gu, ' ').trim();
	const characters = [...plain];
	if (characters.length <= maxCharacters) return plain;
	const start = characters.slice(0, maxCharacters).join('');
	return `${start.replace(/\s\S*$/u, '')} …`;
}
