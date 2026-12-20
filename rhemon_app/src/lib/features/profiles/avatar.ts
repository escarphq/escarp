// SPDX-License-Identifier: AGPL-3.0-only

const DEFAULT_AVATAR_COLORS = 8;

export type AvatarSize = 'small' | 'large' | 'profile';

export function readDefaultAvatarColor(value: unknown): number {
	const isColor =
		typeof value === 'number' &&
		Number.isInteger(value) &&
		value >= 0 &&
		value < DEFAULT_AVATAR_COLORS;
	return isColor ? value : 0;
}
