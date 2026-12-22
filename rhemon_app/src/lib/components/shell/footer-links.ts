// SPDX-License-Identifier: AGPL-3.0-only

import { resolve } from '$app/paths';
import type { ResolvedPathname } from '$app/types';
import {
	RHEMON_LEGAL_NOTICE_URL,
	RHEMON_PRIVACY_URL,
	RHEMON_SOURCE_CODE_URL,
	RHEMON_TERMS_URL
} from '$app/env/public';
import { resolveHelpEntryPath, resolveHelpHomePath } from '#lib/features/help/links.ts';
import { m } from '#lib/paraglide/messages.js';

export type FooterLink = { label: () => string } & (
	{ external: false; href: ResolvedPathname } | { external: true; href: string }
);

export interface FooterGroup {
	title: () => string;
	links: FooterLink[];
}

export const REPOSITORY_URL = 'https://github.com/rhemonproject/rhemon';

const CONTENT_LICENSING = { kind: 'policy', slug: 'content-licensing' } as const;

export function resolveContentLicensingPath(): ResolvedPathname {
	return resolveHelpEntryPath(CONTENT_LICENSING);
}

export function listFooterGroups(): FooterGroup[] {
	return [
		{
			title: m.footer_rhemon,
			links: [
				helpLink(m.footer_about, { kind: 'article', slug: 'what-is-rhemon' }),
				helpLink(m.footer_mission, { kind: 'article', slug: 'our-mission' }),
				{ label: m.footer_recent_changes, external: false, href: resolve('/changes') }
			]
		},
		{
			title: m.footer_resources,
			links: [
				{ label: m.footer_help, external: false, href: resolveHelpHomePath() },
				helpLink(m.footer_self_hosting, { kind: 'article', slug: 'run-your-own-instance' }),
				{
					label: m.footer_source_code,
					external: true,
					href: RHEMON_SOURCE_CODE_URL ?? REPOSITORY_URL
				}
			]
		},
		{
			title: m.footer_policies,
			links: [
				helpLink(m.footer_community_guidelines, { kind: 'policy', slug: 'community-guidelines' }),
				helpLink(m.footer_editorial_standards, { kind: 'policy', slug: 'editorial-philosophy' }),
				helpLink(m.footer_inclusion, { kind: 'policy', slug: 'what-belongs-on-rhemon' }),
				helpLink(m.footer_licensing, CONTENT_LICENSING),
				helpLink(m.footer_moderation, { kind: 'policy', slug: 'moderation' }),
				{ label: m.footer_report, external: false, href: resolve('/report') }
			]
		}
	];
}

export function listLegalLinks(): FooterLink[] {
	return [
		...listConfiguredLink(m.footer_terms, RHEMON_TERMS_URL),
		...listConfiguredLink(m.footer_privacy, RHEMON_PRIVACY_URL),
		...listConfiguredLink(m.footer_legal_notice, RHEMON_LEGAL_NOTICE_URL)
	];
}

function helpLink(
	label: () => string,
	entry: Parameters<typeof resolveHelpEntryPath>[0]
): FooterLink {
	return { label, external: false, href: resolveHelpEntryPath(entry) };
}

function listConfiguredLink(label: () => string, href: string | undefined): FooterLink[] {
	return href === undefined ? [] : [{ label, external: true, href }];
}
