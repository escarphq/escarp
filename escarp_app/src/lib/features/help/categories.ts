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

interface HelpCategoryDefinition {
	title: string;
	description: string;
	icon: Component<LucideProps>;
}

export const HELP_CATEGORIES = {
	'getting-started': {
		title: 'Getting Started',
		description: 'What Escarp is and how to take your first steps.',
		icon: Compass
	},
	'account-security': {
		title: 'Account & Security',
		description: 'Your password, your sessions and your account settings.',
		icon: KeyRound
	},
	'reading-discovering': {
		title: 'Reading & Discovering',
		description: 'Finding articles, checking sources and adjusting the display.',
		icon: BookOpen
	},
	'writing-editing': {
		title: 'Writing & Editing',
		description: 'Writing articles, citing sources and working with revisions.',
		icon: PenLine
	},
	'escarp-studio': {
		title: 'Escarp Studio',
		description: 'Designing articles for every screen size.',
		icon: PenTool
	},
	'media-licensing': {
		title: 'Media & Licensing',
		description: 'Images, their credits and the licenses behind them.',
		icon: Images
	},
	community: {
		title: 'Community',
		description: 'Working together with other contributors.',
		icon: UsersRound
	},
	'safety-moderation': {
		title: 'Safety & Moderation',
		description: 'Reporting problems and understanding moderation.',
		icon: ShieldCheck
	},
	'policies-guidelines': {
		title: 'Policies & Guidelines',
		description: 'The rules for content and conduct on Escarp.',
		icon: ScrollText
	},
	'escarp-summit': {
		title: 'Escarp Summit',
		description: 'Information about the Escarp Summit.',
		icon: MountainSnow
	},
	developers: {
		title: 'Developers',
		description: 'Building on the public Escarp API.',
		icon: CodeXml
	},
	'self-hosting': {
		title: 'Self-Hosting',
		description: 'Running an Escarp instance of your own.',
		icon: Server
	},
	troubleshooting: {
		title: 'Troubleshooting',
		description: 'What to do when something does not work as expected.',
		icon: LifeBuoy
	}
} as const satisfies Record<string, HelpCategoryDefinition>;

export type HelpCategorySlug = keyof typeof HELP_CATEGORIES;

export const HELP_CATEGORY_SLUGS = Object.keys(HELP_CATEGORIES) as HelpCategorySlug[];

export const POLICIES_CATEGORY = 'policies-guidelines' satisfies HelpCategorySlug;
