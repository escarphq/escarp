// SPDX-License-Identifier: AGPL-3.0-only

const AVATAR_HUES = [25, 70, 145, 190, 235, 285, 330] as const;
const FNV_OFFSET_BASIS = 0x811c9dc5;
const FNV_PRIME = 0x01000193;

export type AvatarSize = 'small' | 'large' | 'profile';

export function avatarHue(username: string): number {
	let hash = FNV_OFFSET_BASIS;
	for (const character of username) {
		hash ^= character.codePointAt(0) ?? 0;
		hash = Math.imul(hash, FNV_PRIME) >>> 0;
	}
	return AVATAR_HUES[hash % AVATAR_HUES.length];
}

export function avatarInitial(displayName: string, username: string): string {
	const segmenter = new Intl.Segmenter(undefined, { granularity: 'grapheme' });
	for (const source of [displayName.trim(), username]) {
		const first = segmenter.segment(source)[Symbol.iterator]().next();
		if (!first.done) return first.value.segment.toLocaleUpperCase();
	}
	return '';
}
