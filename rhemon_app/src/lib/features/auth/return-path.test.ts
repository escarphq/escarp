// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { readReturnPath, resolveAccessPath, resolveSignInPath } from './return-path.ts';

const ORIGIN = 'https://rhemon.example';

function readFrom(signInPath: string): string | null {
	return readReturnPath(new URL(signInPath, ORIGIN));
}

describe('return paths', () => {
	it('lead to the access page with the path to return to', () => {
		expect(readFrom(resolveAccessPath('/search?q=granite'))).toBe('/search?q=granite');
		expect(resolveAccessPath('/')).toBe('/access?return=%2F');
	});

	it.each([
		'/studio/drafts/new',
		'/studio/en:granite',
		'/studio/translate/0198f2d0-0000-7000-8000-000000000010?language=de',
		'/studio/drafts/new#text',
		'/edit/en:granite',
		'/console/reports?status=received',
		'/articles/en/granite/discussion',
		'/watchlist',
		'/notifications?unread=true',
		'/',
		'/search?q=granite',
		'/changes',
		'/help/article/create-an-account',
		'/@ada'
	])('lead back to %s', (path) => {
		expect(readFrom(resolveSignInPath(path))).toBe(path);
	});

	it('are missing without a parameter', () => {
		expect(readFrom('/login')).toBeNull();
	});

	it.each([
		'https://attacker.example/studio',
		'//attacker.example/studio',
		'/\\attacker.example/studio',
		'\\\\attacker.example/studio',
		'/.//attacker.example/studio',
		'/%2e//attacker.example/studio',
		'/a/..//attacker.example/studio',
		'/./\\attacker.example/studio',
		'/studio/..//attacker.example',
		'/.//@attacker.example',
		'/consoles',
		'/watchlists',
		'/settings/account',
		'/api/v1/auth/session',
		'javascript:alert(1)',
		'studio/drafts/new',
		''
	])('are ignored for %s', (value) => {
		const signInPath = `/login?${new URLSearchParams({ return: value })}`;
		expect(readFrom(signInPath)).toBeNull();
	});
});
