// SPDX-License-Identifier: AGPL-3.0-only

import { resolve } from '$app/paths';
import type { ResolvedPathname } from '$app/types';
import { resolveHelpEntryPath, resolveHelpHomePath } from '#lib/features/help/links.ts';
import { m } from '#lib/paraglide/messages.js';

export interface SiteNavigationItem {
	label: string;
	href: ResolvedPathname;
	preloadData?: 'false' | 'tap';
}

export interface SiteNavigationGroup {
	id: 'explore' | 'contribute' | 'information';
	title: string;
	items: SiteNavigationItem[];
}

interface Availability {
	editing: boolean;
	signedIn: boolean;
	watching: boolean;
}

export function listSiteNavigation(available: Availability): SiteNavigationGroup[] {
	const editing = available.editing && available.signedIn;
	return [
		{
			id: 'explore',
			title: m.navigation_explore(),
			items: [
				{ label: m.navigation_start(), href: resolve('/'), preloadData: 'tap' },
				{ label: m.navigation_random_article(), href: resolve('/random'), preloadData: 'false' },
				{ label: m.navigation_recent_changes(), href: resolve('/changes') }
			]
		},
		{
			id: 'contribute',
			title: m.home_contribute_title(),
			items: [
				...(editing
					? [
							{ label: m.account_create_article(), href: resolve('/edit/drafts/new') },
							{ label: m.simple_all_drafts(), href: resolve('/edit') }
						]
					: []),
				...(available.watching
					? [
							{ label: m.account_watchlist(), href: resolve('/watchlist') },
							{ label: m.account_notifications(), href: resolve('/notifications') }
						]
					: []),
				{
					label: m.footer_inclusion(),
					href: resolveHelpEntryPath({ kind: 'policy', slug: 'what-belongs-on-rhemon' })
				},
				{
					label: m.footer_community_guidelines(),
					href: resolveHelpEntryPath({ kind: 'policy', slug: 'community-guidelines' })
				}
			]
		},
		{
			id: 'information',
			title: m.navigation_information(),
			items: [
				{
					label: m.footer_about(),
					href: resolveHelpEntryPath({ kind: 'article', slug: 'what-is-rhemon' })
				},
				{ label: m.footer_help(), href: resolveHelpHomePath() }
			]
		}
	];
}
