// SPDX-License-Identifier: AGPL-3.0-only

import { isRedirect } from '@sveltejs/kit';
import { beforeEach, describe, expect, it } from 'vitest';
import { baseLocale, locales, overwriteGetLocale } from '#lib/paraglide/runtime.js';
import { findHelpDocument } from './documents.server.ts';
import { redirectRenamedHelpEntry } from './renamed-entries.ts';
import type { HelpEntry } from './types.ts';

function findRedirect(kind: HelpEntry['kind'], slug: string) {
	try {
		redirectRenamedHelpEntry(kind, slug);
	} catch (thrown) {
		if (isRedirect(thrown)) return thrown;
		throw thrown;
	}
	return undefined;
}

describe.each(locales)('renamed help entries in %s', (locale) => {
	const help = locale === baseLocale ? '/help' : `/help/${locale}`;

	beforeEach(() => overwriteGetLocale(() => locale));

	it.each([
		['article', 'what-is-escarp', 'article', 'what-is-rhemon'],
		['policy', 'what-belongs-on-escarp', 'policies', 'what-belongs-on-rhemon']
	] as const)('redirects the %s %s permanently', async (kind, formerSlug, area, slug) => {
		const redirect = findRedirect(kind, formerSlug);

		expect(redirect?.status).toBe(308);
		expect(redirect?.location).toMatch(new RegExp(`${help}/${area}/${slug}$`));
		expect(await findHelpDocument(kind, slug)).not.toBeNull();
	});

	it('leaves other addresses alone', () => {
		expect(findRedirect('article', 'what-is-rhemon')).toBeUndefined();
		expect(findRedirect('policy', 'what-is-escarp')).toBeUndefined();
		expect(findRedirect('article', 'unknown')).toBeUndefined();
	});
});
