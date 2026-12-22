// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { readIdentityKind } from './identity-kind.ts';

describe('readIdentityKind', () => {
	it('reads bots', () => {
		expect(readIdentityKind('bot')).toBe('bot');
	});

	it.each(['user', undefined, null, 'Bot', 'robot', 1])('reads %j as a user', (value) => {
		expect(readIdentityKind(value)).toBe('user');
	});
});
