// SPDX-License-Identifier: AGPL-3.0-only

const CONTROL_CHARACTERS = /\p{Cc}/gu;
const NAME_FORBIDDEN_CHARACTER = /[\p{Cc}\p{Cs}\u2028\u2029\u202a-\u202e\u2066-\u2069]/u;
const WHITE_SPACE = /^\p{White_Space}$/u;
const INVISIBLE_CHARACTERS = new Set([
	'\u115f',
	'\u1160',
	'\u200b',
	'\u200c',
	'\u200d',
	'\u2060',
	'\u2800',
	'\u3164',
	'\ufeff',
	'\uffa0'
]);

function hasVisibleCharacter(text: string): boolean {
	return [...text].some(
		(character) => !WHITE_SPACE.test(character) && !INVISIBLE_CHARACTERS.has(character)
	);
}

export function isValidName(text: string, maxCharacters: number): boolean {
	return (
		hasVisibleCharacter(text) &&
		!NAME_FORBIDDEN_CHARACTER.test(text) &&
		!isLongerThan(text, maxCharacters)
	);
}

export function cleanName(input: string, maxCharacters: number): string | undefined {
	const allowed = [...input].filter((character) => !NAME_FORBIDDEN_CHARACTER.test(character));
	const name = [...allowed.join('').trim()].slice(0, maxCharacters).join('').trim();
	return isValidName(name, maxCharacters) ? name : undefined;
}

export function isLongerThan(text: string, maxCharacters: number): boolean {
	return text.length > maxCharacters && [...text].length > maxCharacters;
}

export function collapseControlCharacters(text: string): string {
	return text.replace(CONTROL_CHARACTERS, ' ');
}
