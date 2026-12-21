// SPDX-License-Identifier: AGPL-3.0-only

const CONTROL_CHARACTERS = /\p{Cc}/gu;

export function isLongerThan(text: string, maxCharacters: number): boolean {
	return text.length > maxCharacters && [...text].length > maxCharacters;
}

export function collapseControlCharacters(text: string): string {
	return text.replace(CONTROL_CHARACTERS, ' ');
}
