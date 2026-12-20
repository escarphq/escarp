// SPDX-License-Identifier: AGPL-3.0-only

const CONTROL_CHARACTERS = /\p{Cc}/gu;

export function collapseControlCharacters(text: string): string {
	return text.replace(CONTROL_CHARACTERS, ' ');
}
