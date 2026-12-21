// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { page, userEvent } from 'vitest/browser';
import { closePage, openPage, query } from '#lib/testing/page-harness.ts';
import { page as pageState } from '#lib/testing/page-state.ts';
import { ACCOUNT_ID, refuse, serveConsoleApi, type ApiAnswer } from '../console-api.fixture.ts';
import { goto } from '$app/navigation';
import {
	createArticleResult,
	createCheckBody,
	FIRST_ID,
	HEAD_ID,
	MIDDLE_ID
} from './redaction-api.fixture.ts';
import ListPage from './redaction-list.fixture.svelte';

const WIDTH = 1280;

vi.mock('$app/state', () => import('#lib/testing/page-state.ts'));
vi.mock('$app/navigation', () => ({
	goto: vi.fn(() => Promise.resolve()),
	invalidateAll: vi.fn(() => Promise.resolve()),
	afterNavigate: () => {},
	beforeNavigate: () => {},
	onNavigate: () => {}
}));

const stored = {
	id: FIRST_ID,
	actor_id: ACCOUNT_ID,
	category: 'privacy',
	case_reference: 'CASE-7',
	subject: { type: 'article', id: HEAD_ID },
	targets: { elements: [MIDDLE_ID], revisions: 'all' },
	affected: createArticleResult(FIRST_ID).affected,
	replay_of: null,
	created_at: '2026-12-20T10:00:00Z',
	register: 'written'
};

function serveList(
	permissions: string[],
	redactions: unknown[],
	next: string | null = null,
	check: ApiAnswer = () => Response.json(createCheckBody())
) {
	return serveConsoleApi(permissions, {
		'/api/v1/redactions/cases/': check,
		'/api/v1/redactions': () => Response.json({ redactions, next_before: next })
	});
}

function openAddress(search: string) {
	pageState.url = new URL(`https://rhemon.example/console/redactions${search}`);
}

beforeEach(() => {
	pageState.route.id = '/console/redactions';
	pageState.url = new URL('https://rhemon.example/console/redactions');
});

afterEach(async () => {
	await closePage();
	vi.mocked(goto).mockClear();
});

describe('the list of permanent removals', () => {
	it.each([WIDTH, 320])('explains counts and the register at %i pixels', async (width) => {
		const pending = { ...stored, id: MIDDLE_ID, case_reference: 'CASE-8', register: 'pending' };
		serveList(['content.redact'], [stored, pending], FIRST_ID);
		await openPage(width, ListPage, {});
		await expect.element(page.getByRole('heading', { name: 'CASE-7' })).toBeVisible();
		await expect
			.element(page.getByText(/2 versions cleaned · 1 version with new/).first())
			.toBeVisible();
		await userEvent.click(page.getByText(/Show details/).nth(1));
		await expect.element(page.getByText(/adds the entry to the register auto/)).toBeVisible();
		await expect.element(page.getByText('You', { exact: true }).last()).toBeVisible();
		expect(document.documentElement.scrollWidth).toBe(width);
		expect(query('a[href*="before="]').getAttribute('href')).toBe(
			`/console/redactions?before=${FIRST_ID}`
		);
	});

	it('offers a new removal only with the permission', async () => {
		serveList(['audit_log.read'], []);
		await openPage(WIDTH, ListPage, {});
		await expect.element(page.getByText(/Nothing has been removed permanently/)).toBeVisible();
		expect(document.querySelector('a[href="/console/redactions/new"]')).toBeNull();
	});

	it('offers a retry after a failure', async () => {
		let failing = true;
		serveConsoleApi(['content.redact'], {
			'/api/v1/redactions': () =>
				failing
					? refuse(500, 'internal_error')
					: Response.json({ redactions: [stored], next_before: null })
		});
		await openPage(WIDTH, ListPage, {});
		await expect.element(page.getByText('The removals could not be loaded')).toBeVisible();
		failing = false;
		await userEvent.click(page.getByRole('button', { name: 'Try again' }));
		await expect.element(page.getByRole('heading', { name: 'CASE-7' })).toBeVisible();
		expect(query('a[href="/console/redactions/new"]').textContent).toContain('Remove content');
	});
});

describe('the list filtered by a case reference', () => {
	it('sends the case reference and keeps it when paging', async () => {
		openAddress('?case_reference=CASE-7');
		const calls = serveList(['content.redact'], [stored], FIRST_ID);
		await openPage(WIDTH, ListPage, {});
		await expect.element(page.getByRole('heading', { name: 'CASE-7' })).toBeVisible();
		const request = calls.find(({ path }) => path.startsWith('/api/v1/redactions?'));
		expect(request?.path).toBe('/api/v1/redactions?limit=50&case_reference=CASE-7');
		await expect.element(page.getByLabelText('Case reference')).toHaveValue('CASE-7');
		expect(query('a[href*="before="]').getAttribute('href')).toBe(
			`/console/redactions?case_reference=CASE-7&before=${FIRST_ID}`
		);
	});

	it('puts a valid case reference into the address and rejects an invalid one', async () => {
		serveList(['content.redact'], [stored]);
		await openPage(WIDTH, ListPage, {});
		await userEvent.fill(page.getByLabelText('Case reference'), 'no good');
		await userEvent.click(page.getByRole('button', { name: 'Show removals' }));
		await expect.element(page.getByText(/Use only the letters A to Z/)).toBeVisible();
		expect(goto).not.toHaveBeenCalled();
		await userEvent.fill(page.getByLabelText('Case reference'), ' CASE-7 ');
		await userEvent.click(page.getByRole('button', { name: 'Show removals' }));
		await vi.waitFor(() => expect(goto).toHaveBeenCalled());
		expect(vi.mocked(goto).mock.calls[0][0]).toBe('/console/redactions?case_reference=CASE-7');
	});

	it('asks for nothing when the address holds an invalid case reference', async () => {
		openAddress('?case_reference=no%20good');
		const calls = serveList(['content.redact'], [stored]);
		await openPage(WIDTH, ListPage, {});
		await expect.element(page.getByText(/Use only the letters A to Z/).first()).toBeVisible();
		expect(calls.some(({ path }) => path.startsWith('/api/v1/redactions'))).toBe(false);
		expect(page.getByRole('button', { name: 'Check this case' }).elements()).toHaveLength(0);
	});

	it('says so when no removal has the case reference', async () => {
		openAddress('?case_reference=CASE-9');
		serveList(['content.redact'], []);
		await openPage(WIDTH, ListPage, {});
		await expect
			.element(page.getByText('No permanent removal is recorded under this case reference.'))
			.toBeVisible();
	});
});

describe('checking a case', () => {
	function checkRequests(calls: readonly { path: string }[]) {
		return calls.filter(({ path }) => path.includes('/cases/'));
	}

	it('offers the check only to accounts that may remove content', async () => {
		openAddress('?case_reference=CASE-7');
		serveList(['audit_log.read'], [stored]);
		await openPage(WIDTH, ListPage, {});
		await expect.element(page.getByRole('heading', { name: 'CASE-7' })).toBeVisible();
		expect(page.getByRole('button', { name: 'Check this case' }).elements()).toHaveLength(0);
	});

	it('does not check anything before the button is pressed', async () => {
		openAddress('?case_reference=CASE-7');
		const calls = serveList(['content.redact'], [stored]);
		await openPage(WIDTH, ListPage, {});
		await expect.element(page.getByRole('button', { name: 'Check this case' })).toBeVisible();
		expect(checkRequests(calls)).toHaveLength(0);
	});

	it('reports that nothing is left without claiming more', async () => {
		openAddress('?case_reference=CASE-7');
		const calls = serveList(['content.redact'], [stored]);
		await openPage(WIDTH, ListPage, {});
		await userEvent.click(page.getByRole('button', { name: 'Check this case' }));
		await expect.element(page.getByText('Nothing left to review')).toBeVisible();
		expect(checkRequests(calls).map(({ path }) => path)).toEqual([
			'/api/v1/redactions/cases/CASE-7/check'
		]);
		expect(query('main').textContent).toContain('no removed element in a stored version');
		expect(query('main').textContent).not.toContain('Some content needs a manual review');
		expect(document.activeElement?.getAttribute('role')).toBe('status');
	});

	it.each([WIDTH, 320])('lists what must be reviewed by hand at %i pixels', async (width) => {
		openAddress('?case_reference=CASE-7');
		serveList(['content.redact'], [stored], null, () =>
			Response.json(
				createCheckBody({
					article_hits: [
						{ article_id: HEAD_ID, revision_id: FIRST_ID, element_ids: [MIDDLE_ID, FIRST_ID] }
					],
					article_hits_truncated: true,
					profile_hits: [{ profile_id: ACCOUNT_ID, element_id: MIDDLE_ID }],
					renamed_hits: [{ article_id: HEAD_ID, revision_id: MIDDLE_ID, element_id: FIRST_ID }],
					translations: [{ article_id: HEAD_ID, source_revision_id: null }],
					left_in_place: [
						{ redaction_id: FIRST_ID, revision_id: MIDDLE_ID, treatment: 'unchanged' }
					],
					register_entries: [
						{ kind: 'redaction', id: FIRST_ID, register: 'written' },
						{ kind: 'media_removal', id: MIDDLE_ID, register: 'pending' }
					]
				})
			)
		);
		await openPage(width, ListPage, {});
		await userEvent.click(page.getByRole('button', { name: 'Check this case' }));
		await expect.element(page.getByText('Some content needs a manual review')).toBeVisible();
		const text = query('main').textContent;
		expect(text).toContain('More than 10,000 versions still contain a removed element');
		expect(text).toContain('1 version still contains a removed element');
		expect(text).toContain('2 elements');
		expect(text).toContain('1 public profile still contains a removed element');
		expect(text).toContain('1 version holds an element under an earlier identifier');
		expect(text).toContain('1 translation to review by hand');
		expect(text).toContain('1 version kept on purpose');
		expect(text).toContain('1 of 2 entries are not yet in the takedown register.');
		expect(text).not.toContain('Nothing left to review');
		expect(query(`a[href="/articles/${HEAD_ID}"]`)).toBeTruthy();
		expect(document.documentElement.scrollWidth).toBe(width);
	});

	it('explains an unknown case reference', async () => {
		openAddress('?case_reference=CASE-7');
		serveList(['content.redact'], [], null, () => refuse(404, 'not_found'));
		await openPage(WIDTH, ListPage, {});
		await userEvent.click(page.getByRole('button', { name: 'Check this case' }));
		await expect.element(page.getByText('The case could not be checked')).toBeVisible();
		await expect
			.element(page.getByText(/No removal and no image removal is recorded under this case/))
			.toBeVisible();
	});

	it('explains a busy server and runs the check again on request', async () => {
		openAddress('?case_reference=CASE-7');
		let busy = true;
		const calls = serveList(['content.redact'], [stored], null, () =>
			busy
				? Response.json(
						{ error: { code: 'service_busy', message: '' } },
						{ status: 503, headers: { 'Retry-After': '30' } }
					)
				: Response.json(createCheckBody())
		);
		await openPage(WIDTH, ListPage, {});
		await userEvent.click(page.getByRole('button', { name: 'Check this case' }));
		await expect.element(page.getByText(/Try again in 30 seconds/)).toBeVisible();
		busy = false;
		await userEvent.click(page.getByRole('button', { name: 'Try again' }));
		await expect.element(page.getByText('Nothing left to review')).toBeVisible();
		expect(checkRequests(calls)).toHaveLength(2);
	});

	it('shows that the check is running while the server works', async () => {
		openAddress('?case_reference=CASE-7');
		serveList(['content.redact'], [stored]);
		const answer = globalThis.fetch;
		let release: () => void = () => {};
		const gate = new Promise<void>((resolve) => (release = resolve));
		vi.stubGlobal('fetch', async (input: RequestInfo | URL, init?: RequestInit) => {
			const address = input instanceof Request ? input.url : String(input);
			if (address.includes('/cases/')) await gate;
			return answer(input, init);
		});
		await openPage(WIDTH, ListPage, {});
		await userEvent.click(page.getByRole('button', { name: 'Check this case' }));
		await expect.element(page.getByText(/can take a few minutes/)).toBeVisible();
		expect(page.getByText('Nothing left to review').elements()).toHaveLength(0);
		release();
		await expect.element(page.getByText('Nothing left to review')).toBeVisible();
	});
});
