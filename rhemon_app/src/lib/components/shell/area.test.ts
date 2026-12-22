// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import type { RouteId } from '$app/types';
import { resolveArea, showsNavigationRail, type Area } from './area.ts';

const ARTICLE = '/articles/[[language=content_language]]/[slug]';

describe('resolveArea', () => {
	it.each<[RouteId | null, Area]>([
		['/', 'encyclopedia'],
		[null, 'encyclopedia'],
		[`${ARTICLE}/discussion`, 'encyclopedia'],
		['/@[username]/contributions', 'encyclopedia'],
		['/edit', 'encyclopedia'],
		['/edit/[article]', 'editor'],
		['/edit/drafts/new', 'editor'],
		['/studio', 'studio'],
		['/studio/drafts/profile', 'studio'],
		['/console/reports', 'general'],
		['/help/[[lang=help_language]]', 'help'],
		['/settings/profile', 'settings'],
		['/login', 'account'],
		['/verify-email', 'account'],
		['/report', 'encyclopedia']
	])('assigns %s to %s', (routeId, area) => {
		expect(resolveArea(routeId, false)).toBe(area);
	});

	it('keeps unknown Help Center addresses in the Help Center', () => {
		expect(resolveArea(null, true, '/help/en/missing')).toBe('help');
		expect(resolveArea(null, true, '/help')).toBe('help');
		expect(resolveArea(null, true, '/helpful')).toBe('encyclopedia');
		expect(resolveArea(null, true, '/articles/en/missing/extra')).toBe('encyclopedia');
	});

	it('leaves the editing frames when a page fails', () => {
		expect(resolveArea('/edit/[article]', true)).toBe('encyclopedia');
		expect(resolveArea('/studio/[article]', true)).toBe('general');
	});
});

describe('showsNavigationRail', () => {
	it('keeps the margin of articles and profiles free', () => {
		expect(showsNavigationRail('/changes', false)).toBe(true);
		expect(showsNavigationRail(ARTICLE, false)).toBe(false);
		expect(showsNavigationRail('/@[username]', false)).toBe(false);
	});

	it('keeps the encyclopedia navigation out of the other areas', () => {
		expect(showsNavigationRail('/help/[[lang=help_language]]', true, 'help')).toBe(false);
		expect(showsNavigationRail(null, true, 'help')).toBe(false);
		expect(showsNavigationRail('/settings/profile', true, 'settings')).toBe(false);
		expect(showsNavigationRail('/changes', false, 'encyclopedia')).toBe(true);
	});

	it('offers the navigation on every error page', () => {
		expect(showsNavigationRail(ARTICLE, true)).toBe(true);
		expect(showsNavigationRail(null, true)).toBe(true);
	});
});
