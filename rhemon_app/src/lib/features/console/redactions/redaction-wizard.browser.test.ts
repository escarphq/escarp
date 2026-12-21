// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { page, userEvent } from 'vitest/browser';
import granite from '#lib/fixtures/documents/granite.json';
import profileDocument from '#lib/fixtures/documents/field-notes-profile.json';
import { closePage, openPage, query } from '#lib/testing/page-harness.ts';
import { page as pageState } from '#lib/testing/page-state.ts';
import {
	CSRF_TOKEN,
	refuse,
	serveConsoleApi,
	type ApiAnswer,
	type ApiCall
} from '../console-api.fixture.ts';
import {
	createArticleDryRun,
	createArticleResult,
	createProfileDryRun,
	createProfileResult,
	createRevisionPreview,
	DIGEST,
	FIRST_ID,
	HEAD_ID,
	MIDDLE_ID,
	OTHER_DIGEST
} from './redaction-api.fixture.ts';
import WizardPage from './redaction-wizard.fixture.svelte';

const WIDTH = 1280;
const ARTICLE_ID = '01a29000-0000-7000-8000-00000000000b';
const PARAGRAPH_ID = '01a28861-2eba-7d34-880e-31973429caf9';
const PROFILE_PARAGRAPH_ID = '0198f2d0-0000-7000-8000-000000000010';
const ARTICLE_URL = 'https://rhemon.example/articles/en/granite';
const PARAGRAPH_TEXT = 'Granite is a coarse-grained intrusive igneous rock';
const SUMMARY = 'Add the private address';

vi.mock('$app/state', () => import('#lib/testing/page-state.ts'));

const articleHead = {
	id: ARTICLE_ID,
	slug: 'granite',
	language: 'en',
	title: 'Granite',
	head_revision_id: HEAD_ID
};

function createRevision(id: string, day: number, summary = '') {
	return {
		id,
		parent_id: null,
		author: { id: ARTICLE_ID, username: 'ada' },
		summary,
		summary_redacted: false,
		created_at: `2026-12-0${day}T10:00:00Z`,
		redacted_at: null
	};
}

function serveArticle(redact: ApiAnswer): ApiCall[] {
	const article = {
		...articleHead,
		revision: createRevision(HEAD_ID, 3),
		document: granite
	};
	return serveConsoleApi(['content.redact', 'media.remove'], {
		'/api/v1/redactions': redact,
		[`/api/v1/articles/${ARTICLE_ID}/revisions/`]: () => Response.json(article),
		[`/api/v1/articles/${ARTICLE_ID}/revisions`]: () =>
			Response.json({
				...articleHead,
				revisions: [
					createRevision(HEAD_ID, 3),
					createRevision(MIDDLE_ID, 2, SUMMARY),
					createRevision(FIRST_ID, 1)
				],
				next_cursor: null
			}),
		[`/api/v1/articles/${ARTICLE_ID}/language-address-changes`]: () =>
			Response.json({ ...articleHead, changes: [], next_cursor: null }),
		'/api/v1/articles/': () => Response.json(article),
		'/api/v1/search': () => refuse(503, 'service_busy')
	});
}

function checkArticle(overrides: Record<string, unknown> = {}): Response {
	const removed = { treatment: 'redacted', elements: [{ id: PARAGRAPH_ID, digest: 'c' }] };
	return Response.json(
		createArticleDryRun({
			revisions: [
				createRevisionPreview(FIRST_ID),
				createRevisionPreview(MIDDLE_ID, { ...removed, has_summary: true }),
				createRevisionPreview(HEAD_ID, removed)
			],
			...overrides
		})
	);
}

function listRedactionCalls(calls: readonly ApiCall[]): ApiCall[] {
	return calls.filter(({ path }) => path === '/api/v1/redactions');
}

function button(name: string | RegExp) {
	return page.getByRole('button', { name });
}

async function chooseArticlePart(): Promise<void> {
	await userEvent.fill(page.getByLabelText('Title or address of the article'), ARTICLE_URL);
	await userEvent.click(button('Find article'));
	await userEvent.click(button('Choose Granite'));
	await userEvent.click(page.getByRole('checkbox', { name: new RegExp(PARAGRAPH_TEXT) }));
	await userEvent.click(page.getByRole('radio', { name: /All versions, including/ }));
	await userEvent.click(button('Next'));
}

async function giveReason(): Promise<void> {
	await userEvent.click(page.getByRole('radio', { name: 'Privacy' }));
	await userEvent.fill(page.getByLabelText('Case reference'), 'CASE-7');
	await userEvent.click(button('Check what will be removed'));
}

async function confirmRemoval(): Promise<void> {
	await userEvent.click(page.getByRole('checkbox', { name: /nobody can undo/ }));
	await userEvent.fill(page.getByLabelText(/CASE-7 to confirm/), 'CASE-7');
}

beforeEach(() => {
	pageState.route.id = '/console/redactions/new';
	pageState.url = new URL('https://rhemon.example/console/redactions/new');
});

afterEach(closePage);

describe('removing article content', () => {
	it('checks first and executes only the confirmed check', async () => {
		const calls = serveArticle(({ body }) =>
			body?.dry_run === true
				? checkArticle()
				: Response.json(createArticleResult(String(body?.id)), { status: 201 })
		);
		await openPage(WIDTH, WizardPage, {});
		await chooseArticlePart();
		await giveReason();

		await expect
			.element(page.getByText('The selected content is deleted from 2 versions.'))
			.toBeVisible();
		await expect.element(page.getByText(/Nothing has been removed yet/)).toBeVisible();
		await expect.element(page.getByText('The summary of 1 affected version stays')).toBeVisible();
		await expect.element(button('Remove permanently')).toBeDisabled();
		await userEvent.click(page.getByRole('checkbox', { name: /nobody can undo/ }));
		await expect.element(button('Remove permanently')).toBeDisabled();
		await userEvent.fill(page.getByLabelText(/CASE-7 to confirm/), 'CASE-8');
		await expect.element(button('Remove permanently')).toBeDisabled();
		await userEvent.fill(page.getByLabelText(/CASE-7 to confirm/), 'CASE-7');
		expect(listRedactionCalls(calls)).toHaveLength(1);
		await userEvent.click(button('Remove permanently'));
		await expect.element(page.getByText('The content was removed permanently')).toBeVisible();
		await expect.element(page.getByText('In the takedown register')).toBeVisible();

		const [checked, executed] = listRedactionCalls(calls);
		expect(checked.body).toEqual({
			id: checked.body?.id,
			category: 'privacy',
			case_reference: 'CASE-7',
			dry_run: true,
			subject: { type: 'article', id: ARTICLE_ID },
			targets: { elements: [PARAGRAPH_ID], revisions: [HEAD_ID, MIDDLE_ID, FIRST_ID] }
		});
		expect(executed.body).toEqual({
			...checked.body,
			dry_run: false,
			confirm_irreversible: true,
			dry_run_digest: DIGEST
		});
		expect(executed.csrfToken).toBe(CSRF_TOKEN);
		expect(listRedactionCalls(calls)).toHaveLength(2);
	});

	it('never puts the content into addresses, titles, storage or logs', async () => {
		const logs = (['log', 'info', 'warn', 'error'] as const).map((method) =>
			vi.spyOn(console, method)
		);
		const calls = serveArticle(() => checkArticle());
		await openPage(WIDTH, WizardPage, {});
		await chooseArticlePart();
		await giveReason();
		await expect.element(button('Remove permanently')).toBeVisible();
		const traces = [
			...calls.map(({ path }) => path),
			...calls.map(({ body }) => JSON.stringify(body)),
			...logs.flatMap(({ mock }) => mock.calls.map((call) => call.map(String).join(' '))),
			document.title,
			location.href,
			JSON.stringify({ ...localStorage, ...sessionStorage })
		].join('\n');
		expect(traces).not.toContain('coarse-grained');
		for (const log of logs) log.mockRestore();
	});

	it('returns to a new check when the article changed', async () => {
		let checks = 0;
		const calls = serveArticle(({ body }) => {
			if (body?.dry_run !== true) {
				return body?.dry_run_digest === OTHER_DIGEST
					? Response.json(createArticleResult(String(body.id)), { status: 201 })
					: refuse(409, 'redaction_changed');
			}
			checks += 1;
			return checks === 1 ? checkArticle() : checkArticle({ dry_run_digest: OTHER_DIGEST });
		});
		await openPage(WIDTH, WizardPage, {});
		await chooseArticlePart();
		await giveReason();
		await confirmRemoval();
		await userEvent.click(button('Remove permanently'));
		await expect.element(page.getByText('The check was repeated')).toBeVisible();
		await expect.element(button('Remove permanently')).toBeDisabled();
		await confirmRemoval();
		await userEvent.click(button('Remove permanently'));
		await expect.element(page.getByText('The content was removed permanently')).toBeVisible();
		expect(new Set(listRedactionCalls(calls).map(({ body }) => body?.id)).size).toBe(1);
	});

	it('repeats an unanswered removal unchanged', async () => {
		let executions = 0;
		const calls = serveArticle(({ body }) => {
			if (body?.dry_run === true) return checkArticle();
			executions += 1;
			return executions === 1
				? refuse(500, 'internal_error')
				: Response.json(createArticleResult(String(body?.id)));
		});
		await openPage(WIDTH, WizardPage, {});
		await chooseArticlePart();
		await giveReason();
		await confirmRemoval();
		await userEvent.click(button('Remove permanently'));
		await expect.element(page.getByText('The result is unknown')).toBeVisible();
		await expect.element(button('Change the selection')).not.toBeInTheDocument();
		await userEvent.click(button('Send the same removal again'));
		await expect.element(page.getByText('The content was removed permanently')).toBeVisible();
		const [, first, second] = listRedactionCalls(calls);
		expect(second.body).toEqual(first.body);
	});

	it('explains that the current version must be edited first', async () => {
		serveArticle(() => refuse(409, 'redaction_requires_edit'));
		await openPage(WIDTH, WizardPage, {});
		await chooseArticlePart();
		await giveReason();
		await expect.element(page.getByText(/Edit the article first and publish/)).toBeVisible();
		await expect.element(button('Remove permanently')).not.toBeInTheDocument();
		await userEvent.click(button('Change the selection'));
		await expect.element(page.getByText('1 selected part')).toBeVisible();
	});

	it('warns about places that keep the content', async () => {
		serveArticle(() =>
			checkArticle({
				revisions: [
					createRevisionPreview(FIRST_ID, { treatment: 'unchanged' }),
					createRevisionPreview(MIDDLE_ID, { treatment: 'redacted' }),
					createRevisionPreview(HEAD_ID, { treatment: 'remapped' })
				],
				head_not_selected_but_holds_target: true,
				open_copies: { articles: [FIRST_ID], profiles: [] }
			})
		);
		await openPage(WIDTH, WizardPage, {});
		await chooseArticlePart();
		await giveReason();
		await expect.element(page.getByText('The current version keeps the content')).toBeVisible();
		await expect.element(page.getByText('1 earlier version keeps the content')).toBeVisible();
		await expect
			.element(page.getByText('The content may still exist in 1 other place'))
			.toBeVisible();
	});

	it('asks for every missing answer before the check', async () => {
		const calls = serveArticle(() => checkArticle());
		await openPage(WIDTH, WizardPage, { articleId: ARTICLE_ID });
		await userEvent.click(button('Next'));
		await expect.element(page.getByText('Choose at least one thing to remove.')).toBeVisible();
		await userEvent.click(page.getByRole('checkbox', { name: new RegExp(SUMMARY) }));
		await userEvent.click(button('Next'));
		await userEvent.click(button('Check what will be removed'));
		await expect.element(page.getByText(/Choose a reason/)).toBeVisible();
		await userEvent.fill(page.getByLabelText('Case reference'), 'two words');
		await userEvent.click(page.getByRole('radio', { name: 'Copyright' }));
		await userEvent.click(button('Check what will be removed'));
		await expect.element(page.getByText(/Use only the letters A to Z/)).toBeVisible();
		expect(listRedactionCalls(calls)).toHaveLength(0);
	});

	it('starts with the case reference of the link', async () => {
		serveArticle(() => checkArticle());
		await openPage(WIDTH, WizardPage, {
			articleId: ARTICLE_ID,
			initialCaseReference: '2026-000042'
		});
		await userEvent.click(page.getByRole('checkbox', { name: new RegExp(SUMMARY) }));
		await userEvent.click(button('Next'));
		await expect.element(page.getByLabelText('Case reference')).toHaveValue('2026-000042');
	});

	it('fits on a phone in every step', async () => {
		serveArticle(() => checkArticle());
		await openPage(320, WizardPage, {});
		const measure = () => document.documentElement.scrollWidth;
		expect(measure()).toBe(320);
		await userEvent.fill(page.getByLabelText('Title or address of the article'), ARTICLE_URL);
		await userEvent.click(button('Find article'));
		await userEvent.click(button('Choose Granite'));
		await userEvent.click(page.getByRole('checkbox', { name: new RegExp(PARAGRAPH_TEXT) }));
		expect(measure()).toBe(320);
		await userEvent.click(page.getByRole('radio', { name: /All versions, including/ }));
		await userEvent.click(button('Next'));
		expect(measure()).toBe(320);
		await giveReason();
		await expect.element(button('Remove permanently')).toBeVisible();
		expect(measure()).toBe(320);
	});
});

describe('removing profile content', () => {
	it('checks and removes the chosen parts', async () => {
		const profile = {
			username: 'grace',
			display_name: 'Grace',
			biography: 'Private phone number',
			default_avatar_color: 1,
			avatar: null,
			registered_at: '2026-01-01T00:00:00Z',
			badges: []
		};
		const calls = serveConsoleApi(['content.redact'], {
			'/api/v1/redactions': ({ body }) =>
				body?.dry_run === true
					? Response.json(
							createProfileDryRun({
								biography: true,
								document: {
									revision_id: FIRST_ID,
									visibility: 'public',
									treatment: 'redacted',
									elements: [{ id: PROFILE_PARAGRAPH_ID, digest: 'c' }]
								}
							})
						)
					: Response.json(createProfileResult(String(body?.id)), { status: 201 }),
			'/api/v1/users/grace/document': () =>
				Response.json({ profile_document: { document: profileDocument, language: 'en' } }),
			'/api/v1/users/grace': () => Response.json({ user: profile })
		});
		await openPage(WIDTH, WizardPage, {});
		await userEvent.click(page.getByRole('radio', { name: 'Profile' }));
		await userEvent.fill(page.getByLabelText('Username'), '@Grace');
		await userEvent.click(button('Open profile'));
		await userEvent.click(page.getByRole('checkbox', { name: /Private phone number/ }));
		await userEvent.click(page.getByRole('radio', { name: 'Selected parts of the profile page' }));
		await userEvent.click(page.getByRole('checkbox', { name: /I write about rocks/ }));
		await userEvent.click(button('Next'));
		await giveReason();
		await expect.element(page.getByText('The biography is deleted.')).toBeVisible();
		await expect.element(page.getByText('These changes do not prevent new entries')).toBeVisible();
		await confirmRemoval();
		await userEvent.click(button('Remove permanently'));
		await expect.element(page.getByText('Not in the takedown register yet')).toBeVisible();
		const [checked, executed] = listRedactionCalls(calls);
		expect(checked.body).toMatchObject({
			dry_run: true,
			subject: { type: 'profile', username: 'grace' },
			targets: { biography: true, elements: [PROFILE_PARAGRAPH_ID] }
		});
		expect(executed.body).toMatchObject({
			id: checked.body?.id,
			dry_run: false,
			confirm_irreversible: true,
			dry_run_digest: DIGEST
		});
	});
});

describe('access', () => {
	it('is refused without the permission to remove content', async () => {
		serveConsoleApi(['audit_log.read'], {});
		await openPage(WIDTH, WizardPage, {});
		await expect.element(page.getByText('No access')).toBeVisible();
		expect(query('main').textContent).not.toContain('Find article');
	});
});
