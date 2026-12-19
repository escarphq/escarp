// SPDX-License-Identifier: AGPL-3.0-only

import { m } from '#lib/paraglide/messages.js';
import type { BadgeCategory, BadgeSummary } from './types.ts';

interface BadgeText {
	name: () => string;
	description: () => string;
}

export const BADGE_CATEGORY_LABELS: Record<BadgeCategory, () => string> = {
	official: m.badge_category_official,
	historical: m.badge_category_historical,
	community: m.badge_category_community,
	summit: m.badge_category_summit
};

const BADGE_TEXTS: ReadonlyMap<string, BadgeText> = new Map([
	['staff', { name: m.badge_staff_name, description: m.badge_staff_description }],
	['moderator', { name: m.badge_moderator_name, description: m.badge_moderator_description }],
	['bot', { name: m.badge_bot_name, description: m.badge_bot_description }],
	[
		'founding_contributor',
		{
			name: m.badge_founding_contributor_name,
			description: m.badge_founding_contributor_description
		}
	],
	[
		'summit_pioneer',
		{ name: m.badge_summit_pioneer_name, description: m.badge_summit_pioneer_description }
	],
	[
		'distinguished_contributor',
		{
			name: m.badge_distinguished_contributor_name,
			description: m.badge_distinguished_contributor_description
		}
	],
	[
		'studio_creator',
		{ name: m.badge_studio_creator_name, description: m.badge_studio_creator_description }
	],
	[
		'widget_developer',
		{ name: m.badge_widget_developer_name, description: m.badge_widget_developer_description }
	],
	['translator', { name: m.badge_translator_name, description: m.badge_translator_description }],
	['summit', { name: m.badge_summit_name, description: m.badge_summit_description }]
]);

export function describeBadge(badge: Pick<BadgeSummary, 'id' | 'name' | 'description'>) {
	const text = BADGE_TEXTS.get(badge.id);
	return {
		name: text?.name() ?? badge.name,
		description: text?.description() ?? badge.description
	};
}
