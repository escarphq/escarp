// SPDX-License-Identifier: AGPL-3.0-only

import { m } from '#lib/paraglide/messages.js';

interface HelpCategoryDefinition {
	title: () => string;
	description: () => string;
}

export const HELP_CATEGORIES = {
	'getting-started': {
		title: m.help_topic_getting_started,
		description: m.help_topic_getting_started_text
	},
	'account-security': {
		title: m.help_topic_account_security,
		description: m.help_topic_account_security_text
	},
	'reading-discovering': {
		title: m.help_topic_reading_discovering,
		description: m.help_topic_reading_discovering_text
	},
	'writing-editing': {
		title: m.help_topic_writing_editing,
		description: m.help_topic_writing_editing_text
	},
	studio: {
		title: m.help_topic_studio,
		description: m.help_topic_studio_text
	},
	'media-licensing': {
		title: m.help_topic_media_licensing,
		description: m.help_topic_media_licensing_text
	},
	community: {
		title: m.help_topic_community,
		description: m.help_topic_community_text
	},
	'safety-moderation': {
		title: m.help_topic_safety_moderation,
		description: m.help_topic_safety_moderation_text
	},
	'policies-guidelines': {
		title: m.help_topic_policies_guidelines,
		description: m.help_topic_policies_guidelines_text
	},
	summit: {
		title: m.help_topic_summit,
		description: m.help_topic_summit_text
	},
	developers: {
		title: m.help_topic_developers,
		description: m.help_topic_developers_text
	},
	'self-hosting': {
		title: m.help_topic_self_hosting,
		description: m.help_topic_self_hosting_text
	},
	troubleshooting: {
		title: m.help_topic_troubleshooting,
		description: m.help_topic_troubleshooting_text
	}
} as const satisfies Record<string, HelpCategoryDefinition>;

export type HelpCategorySlug = keyof typeof HELP_CATEGORIES;

export const HELP_CATEGORY_SLUGS = Object.keys(HELP_CATEGORIES) as HelpCategorySlug[];

export const POLICIES_CATEGORY = 'policies-guidelines' satisfies HelpCategorySlug;

export const LEADING_ENTRIES: Partial<Record<HelpCategorySlug, readonly string[]>> = {
	'getting-started': [
		'what-is-rhemon',
		'getting-started',
		'create-an-account',
		'development-status'
	],
	'policies-guidelines': [
		'community-guidelines',
		'editorial-philosophy',
		'what-belongs-on-rhemon',
		'moderation'
	]
};
