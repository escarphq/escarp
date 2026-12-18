// SPDX-License-Identifier: AGPL-3.0-only

import { isRecord } from '#lib/api/client.ts';

export const BADGE_CATEGORIES = ['official', 'historical', 'community', 'supporter'] as const;

export type BadgeCategory = (typeof BADGE_CATEGORIES)[number];

export interface BadgeSummary {
	id: string;
	name: string;
	description: string;
	category: BadgeCategory;
	shownWithName: boolean;
}

export const BADGE_CATEGORY_LABELS: Record<BadgeCategory, string> = {
	official: 'Official',
	historical: 'Historical',
	community: 'Community',
	supporter: 'Supporter'
};

export function readBadgeSummary(value: unknown): BadgeSummary | null {
	if (!isRecord(value)) return null;
	const { id, name, description, category, shown_with_name: shownWithName } = value;
	if (
		typeof id !== 'string' ||
		typeof name !== 'string' ||
		typeof description !== 'string' ||
		!isBadgeCategory(category) ||
		typeof shownWithName !== 'boolean'
	) {
		return null;
	}
	return { id, name, description, category, shownWithName };
}

export function isShownWithName(badge: BadgeSummary): boolean {
	return badge.category === 'official' || badge.shownWithName;
}

function isBadgeCategory(value: unknown): value is BadgeCategory {
	return BADGE_CATEGORIES.some((category) => category === value);
}
