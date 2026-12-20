// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import type { OwnProfile } from './api.ts';
import {
	createProfileChanges,
	createProfileDraft,
	listConflictingFields,
	rebaseProfileDraft,
	type DraftAvatar
} from './profile-draft.ts';

const FIRST_IMAGE: DraftAvatar = { mediaId: 'first', variants: [], publishedUnder: null };
const SECOND_IMAGE: DraftAvatar = { mediaId: 'second', variants: [], publishedUnder: 'CC BY 4.0' };

const profile: OwnProfile = {
	username: 'ada',
	displayName: 'Ada',
	biography: 'Mathematician',
	defaultAvatarColor: 0,
	avatar: { mediaId: 'first', credit: { author: 'Ada', license: 'CC BY 4.0' }, variants: [] },
	version: 3
};
const base = createProfileDraft(profile);

describe('createProfileChanges', () => {
	it('sends only edited fields', () => {
		expect(createProfileChanges(base, { ...base, biography: 'Analyst' })).toEqual({
			biography: 'Analyst'
		});
	});

	it('ignores surrounding whitespace', () => {
		expect(createProfileChanges(base, { ...base, displayName: ' Ada ' })).toEqual({});
	});

	it('distinguishes removing a picture from keeping it', () => {
		expect(createProfileChanges(base, { ...base, avatar: null }).avatarMediaId).toBeNull();
		expect(createProfileChanges(base, { ...base, avatar: SECOND_IMAGE }).avatarMediaId).toBe(
			'second'
		);
		expect(createProfileChanges(base, base).avatarMediaId).toBeUndefined();
	});
});

describe('rebaseProfileDraft', () => {
	const latest = { displayName: 'Ada L.', biography: 'Writer', avatar: null };

	it('keeps own edits and takes every other field from the latest profile', () => {
		const draft = { ...base, biography: 'Analyst' };
		expect(rebaseProfileDraft(draft, base, latest)).toEqual({
			displayName: 'Ada L.',
			biography: 'Analyst',
			avatar: null
		});
	});

	it('keeps a chosen picture', () => {
		const draft = { ...base, avatar: SECOND_IMAGE };
		expect(rebaseProfileDraft(draft, base, latest).avatar).toBe(SECOND_IMAGE);
	});
});

describe('listConflictingFields', () => {
	it('names fields that both sides changed', () => {
		const draft = { displayName: 'Countess', biography: 'Analyst', avatar: FIRST_IMAGE };
		const latest = { ...base, displayName: 'Ada L.', avatar: null };
		expect(listConflictingFields(draft, base, latest)).toEqual(['displayName']);
	});

	it('does not report a field that both sides changed to the same value', () => {
		const changed = { ...base, biography: 'Analyst' };
		expect(listConflictingFields(changed, base, changed)).toEqual([]);
	});
});
