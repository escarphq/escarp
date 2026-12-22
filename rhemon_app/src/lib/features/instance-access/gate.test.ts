// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { isReachableWithoutAdmission } from './gate.ts';

describe('pages of a private instance', () => {
	it.each([
		'/access',
		'/invite',
		'/login',
		'/register',
		'/verify-email',
		'/verify-email/resend',
		'/forgot-password',
		'/reset-password',
		'/report',
		'/help/[[lang=help_language]]',
		'/help/[[lang=help_language]]/article/[slug]'
	] as const)('open %s to everyone', (route) => {
		expect(isReachableWithoutAdmission(route, 'signed-out')).toBe(true);
	});

	it.each([
		'/',
		'/articles',
		'/search',
		'/changes',
		'/@[username]',
		'/console',
		'/settings/account',
		'/settings/profile',
		'/studio'
	] as const)('keep %s from visitors who are signed out', (route) => {
		expect(isReachableWithoutAdmission(route, 'signed-out')).toBe(false);
	});

	it.each([
		'/settings/account',
		'/settings/preferences',
		'/settings/security',
		'/settings/sessions'
	] as const)('let accounts that wait for access manage %s', (route) => {
		expect(isReachableWithoutAdmission(route, 'waiting')).toBe(true);
	});

	it.each([
		'/settings/profile',
		'/settings/badges',
		'/settings/developer',
		'/settings/developer/new',
		'/settings/developer/[bot]',
		'/',
		'/articles',
		'/notifications'
	] as const)('keep %s from accounts that wait for access', (route) => {
		expect(isReachableWithoutAdmission(route, 'waiting')).toBe(false);
	});

	it('keep account settings closed when the access could not be checked', () => {
		expect(isReachableWithoutAdmission('/settings/account', 'unavailable')).toBe(false);
	});

	it('leave unknown addresses to the page that is not found', () => {
		expect(isReachableWithoutAdmission(null, 'signed-out')).toBe(true);
	});
});
