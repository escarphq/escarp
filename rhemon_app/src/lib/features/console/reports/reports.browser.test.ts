// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, describe, expect, it, vi } from 'vitest';
import { page, userEvent } from 'vitest/browser';
import { closePage, openPage, query } from '#lib/testing/page-harness.ts';
import { createReportApiStub, REFERENCE } from './report-api-stub.ts';
import ReportsFixture from './reports-page.fixture.svelte';
import { ARTICLE_ID, createCaseBody } from './test-fixtures.ts';

vi.mock('$app/state', () => import('#lib/testing/page-state.ts'));

const SECOND_REFERENCE = '2026-000043';
const ADA_ID = '0198f2d0-0000-7000-8000-000000000030';

function createIdentityBody(id: string, username: string) {
	return {
		id,
		username,
		display_name: username,
		kind: 'user',
		verified: true,
		restricted: false
	};
}

afterEach(closePage);

function expectNoHorizontalOverflow(width: number) {
	expect(document.documentElement.scrollWidth).toBeLessThanOrEqual(width);
}

async function openStep(title: string) {
	await userEvent.click(page.getByText(title, { exact: true }));
}

function openForm() {
	return page.elementLocator(query('details[open]'));
}

async function pressButton(name: string) {
	await userEvent.click(page.getByRole('button', { name, exact: true }));
}

describe('the report list', () => {
	it('shows the cases in a table on wide screens', async () => {
		createReportApiStub({
			cases: [
				createCaseBody({ urgency: 'urgent', assigned_username: 'grace' }),
				createCaseBody({
					id: '0198f2d0-0000-7000-8000-000000000003',
					case_reference: SECOND_REFERENCE,
					category: 'privacy',
					status: 'decided'
				})
			]
		});
		await openPage(1280, ReportsFixture, {});
		await expect.element(page.getByRole('table')).toBeVisible();
		const headers = page.getByRole('columnheader');
		await expect.element(headers.nth(0)).toHaveTextContent('Case reference');
		const rows = document.querySelectorAll('tbody tr');
		expect(rows).toHaveLength(2);
		expect(rows[0].textContent).toContain('Copyright');
		expect(rows[0].textContent).toContain('Urgent');
		expect(rows[0].textContent).toContain('Received');
		expect(rows[0].textContent).toContain('grace');
		expect(rows[1].textContent).toContain('Not assessed');
		expect(rows[1].textContent).toContain('Unassigned');
		const link = rows[0].querySelector('a');
		expect(link?.getAttribute('href')).toBe(`/console/reports/${REFERENCE}`);
		expectNoHorizontalOverflow(1280);
	});

	it('stacks the cases on a phone without horizontal scrolling', async () => {
		createReportApiStub({ cases: [createCaseBody({ assigned_username: 'a-very-long-username' })] });
		await openPage(320, ReportsFixture, {});
		await expect.element(page.getByRole('link', { name: REFERENCE })).toBeVisible();
		expect(page.getByRole('table').elements()).toHaveLength(0);
		expect(query('.rows li').textContent).toContain('Assigned to');
		expectNoHorizontalOverflow(320);
	});

	it('loads the filter from the URL and asks the API for it', async () => {
		const api = createReportApiStub();
		await openPage(1280, ReportsFixture, { search: '?status=closed&category=privacy' });
		await expect.element(page.getByRole('link', { name: REFERENCE })).toBeVisible();
		const listRequest = api.requests.find((request) => request.path.startsWith('/api/v1/reports?'));
		expect(listRequest?.path).toBe('/api/v1/reports?status=closed&category=privacy&limit=50');
		expect((document.querySelector('select') as HTMLSelectElement).value).toBe('closed');
	});

	it('writes a changed filter to the URL and reloads', async () => {
		const api = createReportApiStub();
		const onsearch = vi.fn();
		await openPage(1280, ReportsFixture, { onsearch });
		await expect.element(page.getByRole('link', { name: REFERENCE })).toBeVisible();
		await page.getByLabelText('Status').selectOptions('decided');
		expect(onsearch).toHaveBeenCalledWith('status=decided');
		await vi.waitFor(() =>
			expect(
				api.requests.some((request) => request.path === '/api/v1/reports?status=decided&limit=50')
			).toBe(true)
		);
		await pressButton('Clear filters');
		expect(onsearch).toHaveBeenLastCalledWith('');
	});

	it('offers and sends the further filters', async () => {
		const api = createReportApiStub();
		await openPage(1280, ReportsFixture, {
			search: '?urgency=urgent&assigned_to=me&target_type=article'
		});
		await expect.element(page.getByRole('link', { name: REFERENCE })).toBeVisible();
		expect(document.querySelectorAll('select')).toHaveLength(5);
		expect(
			api.requests.some((request) =>
				request.path.includes('urgency=urgent&assigned_to=me&target_type=article')
			)
		).toBe(true);
	});

	it('loads more cases with the cursor', async () => {
		const api = createReportApiStub({
			nextCursor: ADA_ID,
			secondPage: [createCaseBody({ id: ADA_ID, case_reference: SECOND_REFERENCE })]
		});
		await openPage(1280, ReportsFixture, {});
		await pressButton('Load more reports');
		await expect.element(page.getByRole('link', { name: SECOND_REFERENCE })).toBeVisible();
		expect(api.requests.at(-1)?.path).toBe(`/api/v1/reports?cursor=${ADA_ID}&limit=50`);
		expect(page.getByRole('button', { name: 'Load more reports' }).elements()).toHaveLength(0);
	});

	it('says so when there are no reports and when filters hide them all', async () => {
		createReportApiStub({ cases: [] });
		await openPage(1280, ReportsFixture, {});
		await expect.element(page.getByText('No reports have been received.')).toBeVisible();
		await closePage();
		createReportApiStub({ cases: [] });
		await openPage(1280, ReportsFixture, { search: '?status=closed' });
		await expect.element(page.getByText('No reports match these filters.')).toBeVisible();
	});

	it('offers a retry when loading fails', async () => {
		const api = createReportApiStub({ listFailure: { status: 500, code: 'internal_error' } });
		await openPage(1280, ReportsFixture, {});
		await expect.element(page.getByText('The reports could not be loaded')).toBeVisible();
		api.clearListFailure();
		await pressButton('Try again');
		await expect.element(page.getByRole('link', { name: REFERENCE })).toBeVisible();
	});

	it('shows the permission state from the server', async () => {
		createReportApiStub({ listFailure: { status: 403, code: 'permission_denied' } });
		await openPage(1280, ReportsFixture, {});
		await expect.element(page.getByText('No access')).toBeVisible();
	});
});

describe('a report case', () => {
	it('shows the metadata, the case file and the history', async () => {
		createReportApiStub();
		await openPage(1280, ReportsFixture, { reference: REFERENCE });
		await expect.element(page.getByRole('heading', { name: REFERENCE })).toBeVisible();
		await expect.element(page.getByText(/Every time this page is opened/)).toBeVisible();
		await expect.element(page.getByText(/The second paragraph is copied\./)).toBeVisible();
		expect(query('main').textContent).toContain('reporter@example.org');
		const here = page.getByRole('link', { name: 'Open on this instance' });
		await expect.element(here).toHaveAttribute('href', '/articles/en/granite');
		const external = page.getByRole('link', { name: /Open the address/ });
		await expect
			.element(external)
			.toHaveAttribute('href', 'https://rhemon.example/articles/en/granite');
		await expect.element(external).toHaveAttribute('rel', 'noopener noreferrer nofollow external');
		expect(query('ol').textContent).toContain('Report received');
		expect(document.title).not.toContain('granite');
		expect(location.href).not.toContain('granite');
	});

	it('does not link an address that is not a web address', async () => {
		createReportApiStub({
			caseFile: {
				target_url: 'javascript:alert(1)',
				description: 'x',
				contact_email: 'reporter@example.org'
			}
		});
		await openPage(1280, ReportsFixture, { reference: REFERENCE });
		await expect.element(page.getByText('javascript:alert(1)')).toBeVisible();
		expect(document.querySelector('a[href^="javascript"]')).toBeNull();
		await expect.element(page.getByText('Not a web address, so it is not linked.')).toBeVisible();
	});

	it('shows a missing case', async () => {
		createReportApiStub();
		await openPage(1280, ReportsFixture, { reference: '2026-999999' });
		await expect.element(page.getByText('Case not found')).toBeVisible();
	});

	it('shows only the steps the current state allows', async () => {
		createReportApiStub({ status: 'closed' });
		await openPage(1280, ReportsFixture, { reference: REFERENCE });
		await expect.element(page.getByText('Reopen the case', { exact: true })).toBeVisible();
		await expect.element(page.getByText('Add a note', { exact: true })).toBeVisible();
		expect(page.getByText('Close the case', { exact: true }).elements()).toHaveLength(0);
		expect(page.getByText('Assign', { exact: true }).elements()).toHaveLength(0);
	});

	it('takes a case from received to closed', async () => {
		const api = createReportApiStub();
		await openPage(1280, ReportsFixture, { reference: REFERENCE });
		await expect.element(page.getByText('Confirm receipt', { exact: true })).toBeVisible();

		await openStep('Confirm receipt');
		await userEvent.fill(openForm().getByLabelText('Note (optional)'), 'Looks plausible.');
		await pressButton('Record receipt');
		await expect.element(page.getByText('Receipt recorded.')).toBeVisible();
		expect(document.activeElement?.getAttribute('role')).toBe('status');

		await openStep('Assess the report');
		await userEvent.fill(openForm().getByLabelText('Articles'), '');
		await openForm().getByLabelText('Urgency').selectOptions('urgent');
		await pressButton('Record assessment');
		await expect.element(page.getByText('Assessment recorded.')).toBeVisible();

		await openStep('Record the decision');
		await pressButton('Record decision');
		await expect.element(page.getByText(/Choose a decision\./)).toBeVisible();
		await openForm().getByLabelText('Decision', { exact: true }).selectOptions('text_redacted');
		await pressButton('Record decision');
		await expect.element(page.getByRole('dialog', { name: 'Record this decision?' })).toBeVisible();
		await pressButton('Cancel');
		expect(api.eventKinds()).toEqual(['acknowledged', 'assessment']);
		await pressButton('Record decision');
		await userEvent.click(
			page.getByRole('dialog').getByRole('button', { name: 'Record decision', exact: true })
		);
		await expect.element(page.getByText('Decision recorded.')).toBeVisible();

		await openStep('Reporter informed');
		await expect.element(openForm().getByText(/Rhemon sends no message to anyone\./)).toBeVisible();
		await pressButton('Record notification');
		await expect.element(page.getByText('Notification of the reporter recorded.')).toBeVisible();

		await openStep('Close the case');
		await pressButton('Close case');
		await userEvent.click(
			page.getByRole('dialog').getByRole('button', { name: 'Close case', exact: true })
		);
		await expect.element(page.getByText('Case closed.')).toBeVisible();

		expect(api.eventKinds()).toEqual([
			'acknowledged',
			'assessment',
			'decided',
			'reporter_informed',
			'closed'
		]);
		const decided = api.writes().find((request) => request.body?.kind === 'decided');
		expect(decided?.body).toMatchObject({ decision: 'text_redacted' });
		const assessment = api.writes().find((request) => request.body?.kind === 'assessment');
		expect(assessment?.body).toMatchObject({ urgency: 'urgent', affected: { articles: [] } });
		await expect.element(page.getByText('Reopen the case', { exact: true })).toBeVisible();
		expect(query('ol').querySelectorAll('li')).toHaveLength(6);
		expect(query('ol').textContent).toContain('Looks plausible.');
		expectNoHorizontalOverflow(1280);
	});

	it('reloads and explains when the server refuses a step', async () => {
		const api = createReportApiStub();
		await openPage(1280, ReportsFixture, { reference: REFERENCE });
		await expect.element(page.getByText('Confirm receipt', { exact: true })).toBeVisible();
		api.changeStatusElsewhere('acknowledged');
		await openStep('Confirm receipt');
		await pressButton('Record receipt');
		await expect.element(page.getByText('The case has changed')).toBeVisible();
		await expect.element(page.getByText(/Someone else changed this case/)).toBeVisible();
		await expect.element(page.getByText('Assess the report', { exact: true })).toBeVisible();
		expect(page.getByText('Confirm receipt', { exact: true }).elements()).toHaveLength(0);
	});

	it('shows a rejected assignee at the field', async () => {
		createReportApiStub();
		await openPage(1280, ReportsFixture, { reference: REFERENCE });
		await openStep('Assign');
		await userEvent.fill(openForm().getByLabelText('Username of the handler'), 'nobody');
		await pressButton('Assign case');
		await expect.element(page.getByText(/This account cannot handle reports/)).toBeVisible();
	});

	it('offers the accounts that can handle reports and sends the chosen username', async () => {
		const api = createReportApiStub({
			handlers: [
				{
					id: ADA_ID,
					username: 'grace',
					display_name: 'Grace',
					kind: 'user',
					verified: true,
					restricted: null
				}
			]
		});
		await openPage(1280, ReportsFixture, { reference: REFERENCE });
		await openStep('Assign');
		await expect
			.element(openForm().getByText(/Choose a suggestion or type a username/))
			.toBeVisible();
		expect(
			api.requests.some(
				(request) => request.path === '/api/v1/identities?permission=reports.manage&limit=100'
			)
		).toBe(true);
		const options = [...document.querySelectorAll('datalist option')];
		expect(options.map((option) => option.getAttribute('value'))).toEqual(['grace']);
		expect(options[0].textContent).toBe('Grace');
		await userEvent.fill(openForm().getByLabelText('Username of the handler'), 'grace');
		await pressButton('Assign case');
		await expect.element(page.getByText('Assignment recorded.')).toBeVisible();
		expect(api.writes().at(-1)?.body).toMatchObject({ kind: 'assigned', assigned_to: 'grace' });
	});

	it('keeps free entry when the accounts cannot be loaded or there are none', async () => {
		createReportApiStub({ handlers: 'failure' });
		await openPage(1280, ReportsFixture, { reference: REFERENCE });
		await openStep('Assign');
		await expect.element(openForm().getByText(/The accounts could not be loaded/)).toBeVisible();
		expect(document.querySelector('datalist')).toBeNull();
		await userEvent.fill(openForm().getByLabelText('Username of the handler'), 'nobody');
		await pressButton('Assign case');
		await expect.element(page.getByText(/This account cannot handle reports/)).toBeVisible();
		await closePage();

		createReportApiStub({ handlers: [] });
		await openPage(1280, ReportsFixture, { reference: REFERENCE });
		await openStep('Assign');
		await expect.element(openForm().getByText(/No account with the permission/)).toBeVisible();
		expect(document.querySelector('datalist')).toBeNull();
	});

	it('does not ask for accounts before the assign step is opened', async () => {
		const api = createReportApiStub({ handlers: [] });
		await openPage(1280, ReportsFixture, { reference: REFERENCE });
		await expect.element(page.getByText('Assign', { exact: true })).toBeVisible();
		expect(api.requests.some((request) => request.path.startsWith('/api/v1/identities'))).toBe(
			false
		);
	});

	it('requires a note for a note', async () => {
		const api = createReportApiStub();
		await openPage(1280, ReportsFixture, { reference: REFERENCE });
		await openStep('Add a note');
		await pressButton('Add note');
		await expect.element(page.getByText(/Enter a note\./)).toBeVisible();
		expect(api.writes()).toHaveLength(0);
	});

	it('deletes the case file only after the confirmation lists what is lost', async () => {
		const api = createReportApiStub();
		await openPage(1280, ReportsFixture, { reference: REFERENCE });
		await pressButton('Delete case file …');
		const dialog = page.getByRole('dialog', { name: 'Delete the case file?' });
		await expect.element(dialog).toBeVisible();
		const text = (dialog.element() as HTMLElement).textContent;
		for (const lost of [
			'The reported address',
			'The description of the report',
			'The contact address of the reporter',
			'All notes of this case'
		]) {
			expect(text).toContain(lost);
		}
		expect(text).toContain('cannot be undone');
		await pressButton('Cancel');
		expect(api.writes()).toHaveLength(0);
		await expect.element(page.getByText(/The second paragraph is copied\./)).toBeVisible();

		await pressButton('Delete case file …');
		await pressButton('Delete case file permanently');
		await expect
			.element(page.getByText('Case file deleted', { exact: true }).first())
			.toBeVisible();
		expect(api.writes().map((request) => `${request.method} ${request.path}`)).toEqual([
			`DELETE /api/v1/reports/${REFERENCE}/case-file`
		]);
		expect(document.body.textContent).not.toContain('reporter@example.org');
		expect(page.getByText('Add a note', { exact: true }).elements()).toHaveLength(0);
	});

	it('links an article case to the removal and the protection for those who may', async () => {
		createReportApiStub({
			permissions: ['reports.manage', 'content.redact', 'articles.protect', 'accounts.restrict'],
			caseOverrides: { target: { type: 'article', id: ARTICLE_ID } }
		});
		await openPage(1280, ReportsFixture, { reference: REFERENCE });
		await expect
			.element(page.getByRole('link', { name: 'Remove content permanently' }))
			.toHaveAttribute(
				'href',
				`/console/redactions/new?article=${ARTICLE_ID}&case_reference=${REFERENCE}`
			);
		await expect
			.element(page.getByRole('link', { name: 'Manage article protection' }))
			.toHaveAttribute('href', `/console/protection/${ARTICLE_ID}`);
		expect(page.getByRole('link', { name: /Open the account/ }).elements()).toHaveLength(0);
	});

	it('shows only the links the permissions allow', async () => {
		createReportApiStub({
			permissions: ['reports.manage', 'articles.protect'],
			caseOverrides: { target: { type: 'article', id: ARTICLE_ID } }
		});
		await openPage(1280, ReportsFixture, { reference: REFERENCE });
		await expect
			.element(page.getByRole('link', { name: 'Manage article protection' }))
			.toBeVisible();
		expect(page.getByRole('link', { name: 'Remove content permanently' }).elements()).toHaveLength(
			0
		);
	});

	it('links an account case when the profile address names the reported account', async () => {
		createReportApiStub({
			permissions: ['reports.manage', 'accounts.restrict', 'content.redact'],
			handlers: [createIdentityBody(ADA_ID, 'mallory')],
			caseOverrides: { target: { type: 'account', id: ADA_ID } },
			caseFile: {
				target_url: 'https://rhemon.example/@mallory',
				description: 'x',
				contact_email: 'reporter@example.org'
			}
		});
		await openPage(1280, ReportsFixture, { reference: REFERENCE });
		await expect
			.element(page.getByRole('link', { name: 'Open the account of mallory' }))
			.toHaveAttribute('href', '/console/accounts/mallory');
		expect(page.getByRole('link', { name: 'Remove content permanently' }).elements()).toHaveLength(
			0
		);
	});

	it('offers no account link when the address names somebody else', async () => {
		const api = createReportApiStub({
			permissions: ['reports.manage', 'accounts.restrict'],
			handlers: [createIdentityBody(ARTICLE_ID, 'victim')],
			caseOverrides: { target: { type: 'account', id: ADA_ID } },
			caseFile: {
				target_url: 'https://rhemon.example/@victim',
				description: 'x',
				contact_email: 'reporter@example.org'
			}
		});
		await openPage(1280, ReportsFixture, { reference: REFERENCE });
		await vi.waitFor(() =>
			expect(api.requests.some(({ path }) => path.includes('query=victim'))).toBe(true)
		);
		await expect.element(page.getByRole('heading', { name: 'Overview' })).toBeVisible();
		expect(page.getByRole('link', { name: /Open the account/ }).elements()).toHaveLength(0);
	});

	it('offers no links without a matching target or a known username', async () => {
		createReportApiStub({
			permissions: ['reports.manage', 'accounts.restrict', 'content.redact', 'articles.protect'],
			caseOverrides: { target: { type: 'account', id: ADA_ID } }
		});
		await openPage(1280, ReportsFixture, { reference: REFERENCE });
		await expect.element(page.getByRole('heading', { name: 'Overview' })).toBeVisible();
		expect(page.getByText('Related pages').elements()).toHaveLength(0);
	});

	it('shows the target and the affected accounts and comments of a case', async () => {
		createReportApiStub({
			caseOverrides: {
				target: { type: 'comment', id: ADA_ID },
				affected: { articles: [ARTICLE_ID], accounts: [ADA_ID], comments: [ADA_ID] }
			}
		});
		await openPage(1280, ReportsFixture, { reference: REFERENCE });
		const summary = query('dl').textContent;
		expect(summary).toContain('Comment');
		expect(summary).toContain('Affected: Accounts');
		expect(summary).toContain('Affected: Comments');
	});

	it('fits a phone', async () => {
		createReportApiStub({ status: 'in_review' });
		await openPage(320, ReportsFixture, { reference: REFERENCE });
		await expect.element(page.getByText('Record the decision', { exact: true })).toBeVisible();
		await openStep('Assess the report');
		await openStep('Record the decision');
		await openStep('Assign');
		expectNoHorizontalOverflow(320);
	});
});
