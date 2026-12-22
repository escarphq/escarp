// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import type { AccessSettings } from './api.ts';
import { findChange, listConsequences } from './consequences.ts';

const CURRENT: AccessSettings = {
	access: 'public',
	registration: 'open',
	updatedAt: '2026-12-20T10:00:00Z',
	updatedBy: null
};

describe('findChange', () => {
	it('contains only the values that differ', () => {
		expect(findChange(CURRENT, 'public', 'open')).toEqual({});
		expect(findChange(CURRENT, 'private', 'open')).toEqual({ access: 'private' });
		expect(findChange(CURRENT, 'public', 'closed')).toEqual({ registration: 'closed' });
	});
});

describe('listConsequences', () => {
	it('warns that open registration needs admissions on a private Rhemon', () => {
		expect(listConsequences({ access: 'private' }, 'open')).toContain(
			'New accounts must be admitted before they can read Rhemon, because registration stays open.'
		);
		expect(listConsequences({ access: 'private' }, 'invitation_only')).not.toContain(
			'New accounts must be admitted before they can read Rhemon, because registration stays open.'
		);
	});

	it('describes a registration change alone', () => {
		expect(listConsequences({ registration: 'closed' }, 'closed')).toEqual([
			'Nobody can create an account, not even with an invitation code.'
		]);
	});
});
