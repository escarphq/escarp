// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, describe, expect, it, vi } from 'vitest';
import {
	describeAuditAction,
	describeTargetType,
	isKnownAuditAction,
	listActionOptions,
	listTargetOptions
} from './actions.ts';
import { loadAuditPage, readAuditPage, type AuditEntry } from './api.ts';
import { findAuditSubjectName, listAuditDetails } from './details.ts';
import { describeAuditFailure } from './failures.ts';
import {
	createAuditQuery,
	EMPTY_AUDIT_FILTER,
	hasAuditFilter,
	isPeriodReversed,
	readAuditFilter
} from './filter.ts';
import { formatRecordTime } from './format.ts';

const ACTOR_ID = '0198f2d0-0000-7000-8000-000000000030';
const ROLE_ID = '0198f2d0-0000-7000-8000-000000000040';
const ENTRY_ID = '0198f2d0-0000-7000-8000-000000000050';

const entryBody = {
	id: ENTRY_ID,
	occurred_at: '2026-12-20T23:30:00Z',
	action: 'role.deleted',
	actor: { id: ACTOR_ID, username: 'ada' },
	target: { type: 'role', id: ROLE_ID, username: null },
	details: { name: 'Reviewer', holders: [ACTOR_ID] }
};

function readEntry(overrides: Record<string, unknown> = {}): AuditEntry {
	const page = readAuditPage({ entries: [{ ...entryBody, ...overrides }], next_before: null });
	if (page === null) throw new Error('The entry is invalid');
	return page.entries[0];
}

afterEach(() => vi.unstubAllGlobals());

describe('reading the audit log', () => {
	it('reads entries, their actor and the next page', () => {
		expect(readAuditPage({ entries: [entryBody], next_before: ENTRY_ID })).toEqual({
			entries: [
				{
					id: ENTRY_ID,
					occurredAt: '2026-12-20T23:30:00Z',
					action: 'role.deleted',
					actor: { id: ACTOR_ID, username: 'ada' },
					target: { type: 'role', id: ROLE_ID, username: null },
					details: { name: 'Reviewer', holders: [ACTOR_ID] }
				}
			],
			nextBefore: ENTRY_ID
		});
	});

	it('accepts entries of the server and of deleted accounts', () => {
		expect(readEntry({ actor: null }).actor).toBeNull();
		expect(readEntry({ actor: { id: ACTOR_ID, username: null } }).actor?.username).toBeNull();
	});

	it.each([
		['a missing action', { action: undefined }],
		['an actor without an id', { actor: { username: 'ada' } }],
		['a missing target', { target: null }],
		['details that are no object', { details: 'x' }]
	])('rejects a page with %s', (_, overrides) => {
		expect(
			readAuditPage({ entries: [{ ...entryBody, ...overrides }], next_before: null })
		).toBeNull();
	});

	it('sends only the filters that are set', async () => {
		const fetch = vi.fn((path: string) =>
			Promise.resolve(Response.json({ entries: [], next_before: null, path }))
		);
		vi.stubGlobal('fetch', fetch);
		await loadAuditPage(EMPTY_AUDIT_FILTER, null);
		await loadAuditPage(
			{ action: 'role.*', actor: 'ada', targetType: '', from: '2026-12-01', until: '2026-12-31' },
			ENTRY_ID
		);
		const [plain, filtered] = fetch.mock.calls.map(
			([path]) => new URL(path, 'https://rhemon.example').searchParams
		);
		expect(Object.fromEntries(plain)).toEqual({ limit: '50' });
		expect(Object.fromEntries(filtered)).toEqual({
			limit: '50',
			action: 'role.*',
			actor: 'ada',
			from: '2026-12-01T00:00:00Z',
			until: '2027-01-01T00:00:00Z',
			before: ENTRY_ID
		});
	});
});

describe('the audit filter', () => {
	it('survives a round trip through the page address', () => {
		const filter = {
			action: 'content.redacted',
			actor: 'ada',
			targetType: 'redaction',
			from: '2026-12-01',
			until: '2026-12-20'
		};
		expect(readAuditFilter(new URLSearchParams(createAuditQuery(filter, ENTRY_ID)))).toEqual(
			filter
		);
		expect(createAuditQuery(EMPTY_AUDIT_FILTER, null)).toBe('');
		expect(hasAuditFilter(EMPTY_AUDIT_FILTER)).toBe(false);
	});

	it('normalizes names and drops days that do not exist', () => {
		const filter = readAuditFilter(
			new URLSearchParams({ actor: ' @Ada ', from: '2026-02-31', until: 'yesterday' })
		);
		expect(filter).toEqual({ ...EMPTY_AUDIT_FILTER, actor: 'ada' });
	});

	it('recognizes a reversed period', () => {
		const filter = { ...EMPTY_AUDIT_FILTER, from: '2026-12-02', until: '2026-12-01' };
		expect(isPeriodReversed(filter)).toBe(true);
		expect(isPeriodReversed({ ...filter, until: '2026-12-02' })).toBe(false);
	});

	it('keeps an unknown action from the address selectable', () => {
		expect(listActionOptions('badge.awarded').at(-1)).toEqual({
			value: 'badge.awarded',
			label: 'badge.awarded'
		});
	});
});

describe('the actions and targets of accounts, articles and comments', () => {
	it.each([
		['account.restricted', 'Restricted an account'],
		['account.restriction_lifted', 'Lifted the restriction of an account'],
		['article.protected', 'Protected an article'],
		['article.protection_lifted', 'Lifted the protection of an article'],
		['comment.removed', 'Removed a comment'],
		['comment.restored', 'Restored a comment']
	])('names %s', (action, label) => {
		expect(describeAuditAction(action)).toBe(label);
		expect(listActionOptions('').map(({ value }) => value)).toContain(action);
	});

	it('offers the domains of the new actions as filters', () => {
		const options = listActionOptions('');
		expect(options.map(({ value }) => value)).toEqual(
			expect.arrayContaining(['account.*', 'article.*', 'comment.*'])
		);
		expect(options.find(({ value }) => value === 'comment.*')?.label).toBe(
			'Everything about comments'
		);
	});

	it('lets articles and comments be filtered as targets', () => {
		expect(listTargetOptions('').map(({ value }) => value)).toEqual(
			expect.arrayContaining(['article', 'comment'])
		);
		expect(describeTargetType('comment')).toBe('Comment');
	});
});

describe('describing the details of the new actions', () => {
	const detailText = (details: Record<string, unknown>) =>
		Object.fromEntries(listAuditDetails(details).map(({ label, value }) => [label, value]));

	it('shows an end as a date and a missing end as no end', () => {
		const ends = detailText({ expires_at: '2026-12-30T09:30:00Z' }).Ends;
		expect(ends).toContain('UTC');
		expect(ends).not.toContain('2026-12-30T');
		expect(detailText({ expires_at: null }).Ends).toBe('No end');
		expect(detailText({ expires_at: 'soon' }).Ends).toBe('soon');
	});

	it('labels the identifiers, the state and the erasure', () => {
		expect(
			detailText({
				restriction_id: ROLE_ID,
				protection_id: ROLE_ID,
				replaced_protection_id: null,
				article_id: ROLE_ID,
				author_id: ACTOR_ID,
				erased: true,
				state: 'hidden'
			})
		).toEqual({
			Restriction: ROLE_ID,
			Protection: ROLE_ID,
			'Replaced protection': 'None',
			Article: ROLE_ID,
			'Written by': ACTOR_ID,
			'Text erased completely': 'Yes',
			State: 'Hidden'
		});
		expect(detailText({ state: 'future' }).State).toBe('future');
	});
});

describe('explaining a rejected filter', () => {
	const rejected = {
		kind: 'error',
		status: 400,
		code: 'invalid_query',
		retryAfterSeconds: null
	} as const;

	it('names the filter when one is set and the page otherwise', () => {
		expect(describeAuditFailure(rejected, true)).toContain('did not accept this filter.');
		expect(describeAuditFailure(rejected, false)).toContain('this filter or page');
	});
});

describe('describing entries', () => {
	it('names known actions and keeps unknown keys', () => {
		expect(describeAuditAction('role.deleted')).toBe('Deleted a role');
		expect(describeAuditAction('badge.awarded')).toBe('badge.awarded');
		expect(isKnownAuditAction('badge.awarded')).toBe(false);
	});

	it('finds the name of a deleted role in the details', () => {
		expect(findAuditSubjectName(readEntry().details)).toBe('Reviewer');
		expect(findAuditSubjectName({})).toBeNull();
	});

	it('labels known details and shows unknown ones as raw values', () => {
		expect(
			listAuditDetails({
				subject: { type: 'article', id: ROLE_ID },
				category: 'privacy',
				source: 'command_line',
				address_replaced: false,
				permissions: [],
				future: { nested: ['<b>x</b>'] }
			}).map(({ label, value, known }) => [label, value, known])
		).toEqual([
			['Concerns', `Article ${ROLE_ID}`, true],
			['Reason', 'Privacy', true],
			['Source', 'Command line on the server', true],
			['Current address replaced', 'No', true],
			['Permissions', 'None', true],
			['future', '{"nested":["<b>x</b>"]}', false]
		]);
	});

	it('shows times in UTC', () => {
		expect(formatRecordTime('2026-12-20T23:30:00Z')).toMatch(/20.*23:30|20.*11:30/);
		expect(formatRecordTime('2026-12-20T23:30:00Z')).toContain('UTC');
	});
});
