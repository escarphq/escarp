// SPDX-License-Identifier: AGPL-3.0-only

import type { LucideProps } from '@lucide/svelte';
import BookOpen from '@lucide/svelte/icons/book-open';
import CodeXml from '@lucide/svelte/icons/code-xml';
import Compass from '@lucide/svelte/icons/compass';
import Images from '@lucide/svelte/icons/images';
import KeyRound from '@lucide/svelte/icons/key-round';
import LifeBuoy from '@lucide/svelte/icons/life-buoy';
import MountainSnow from '@lucide/svelte/icons/mountain-snow';
import PenLine from '@lucide/svelte/icons/pen-line';
import PenTool from '@lucide/svelte/icons/pen-tool';
import ScrollText from '@lucide/svelte/icons/scroll-text';
import Server from '@lucide/svelte/icons/server';
import ShieldCheck from '@lucide/svelte/icons/shield-check';
import UsersRound from '@lucide/svelte/icons/users-round';
import type { Component } from 'svelte';
import { m } from '#lib/paraglide/messages.js';

interface HelpCategoryDefinition {
	title: () => string;
	description: () => string;
	icon: Component<LucideProps>;
}

export const HELP_CATEGORIES = {
	'getting-started': {
		title: m.help_topic_getting_started,
		description: m.help_topic_getting_started_text,
		icon: Compass
	},
	'account-security': {
		title: m.help_topic_account_security,
		description: m.help_topic_account_security_text,
		icon: KeyRound
	},
	'reading-discovering': {
		title: m.help_topic_reading_discovering,
		description: m.help_topic_reading_discovering_text,
		icon: BookOpen
	},
	'writing-editing': {
		title: m.help_topic_writing_editing,
		description: m.help_topic_writing_editing_text,
		icon: PenLine
	},
	studio: {
		title: m.help_topic_studio,
		description: m.help_topic_studio_text,
		icon: PenTool
	},
	'media-licensing': {
		title: m.help_topic_media_licensing,
		description: m.help_topic_media_licensing_text,
		icon: Images
	},
	community: {
		title: m.help_topic_community,
		description: m.help_topic_community_text,
		icon: UsersRound
	},
	'safety-moderation': {
		title: m.help_topic_safety_moderation,
		description: m.help_topic_safety_moderation_text,
		icon: ShieldCheck
	},
	'policies-guidelines': {
		title: m.help_topic_policies_guidelines,
		description: m.help_topic_policies_guidelines_text,
		icon: ScrollText
	},
	summit: {
		title: m.help_topic_summit,
		description: m.help_topic_summit_text,
		icon: MountainSnow
	},
	developers: {
		title: m.help_topic_developers,
		description: m.help_topic_developers_text,
		icon: CodeXml
	},
	'self-hosting': {
		title: m.help_topic_self_hosting,
		description: m.help_topic_self_hosting_text,
		icon: Server
	},
	troubleshooting: {
		title: m.help_topic_troubleshooting,
		description: m.help_topic_troubleshooting_text,
		icon: LifeBuoy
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
