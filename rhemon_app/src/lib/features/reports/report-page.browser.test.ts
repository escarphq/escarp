// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { page } from 'vitest/browser';
import { closePage, openPage, query, signOutTestAccount } from '#lib/testing/page-harness.ts';
import ReportRoute from '../../../routes/report/+page.svelte';
import type { ReportTarget } from './api.ts';
import type { ReportContactLoad } from './contact.ts';

const DEADLINE_WORDING = /\b(48|72)\b|\bhours?\b|\bdays?\b|\bwithin\b|Stunden|Tage/i;
const ADDRESS = 'https://rhemon.example/articles/granite';
const CASE_REFERENCE = '2026-000042';
const COMMENT_ID = '01a28e00-0000-7000-8000-0000000000c1';

const WITH_EMAIL_AND_URL: ReportContactLoad = {
	status: 'ready',
	contact: {
		email: 'reports@operator.example',
		url: 'https://operator.example/report',
		form: false
	}
};
const WITHOUT_CONTACT: ReportContactLoad = { status: 'ready', contact: { form: false } };
const WITH_FORM: ReportContactLoad = {
	status: 'ready',
	contact: { email: 'reports@operator.example', form: true }
};

vi.mock('$app/state', () => import('#lib/testing/page-state.ts'));

beforeEach(signOutTestAccount);

afterEach(async () => {
	await closePage();
});

async function openReport(
	contact: ReportContactLoad,
	address = '',
	target: ReportTarget | null = null
) {
	await openPage(1280, ReportRoute, { params: {}, data: { contact, address, target } });
}

function stubReportApi(status: number, body: unknown) {
	const send = vi.fn<typeof fetch>(() => Promise.resolve(Response.json(body, { status })));
	vi.stubGlobal('fetch', send);
	return send;
}

async function fillForm() {
	await page.getByRole('radio', { name: /Copyright/ }).click();
	await page.getByLabelText('Address of the content').fill(ADDRESS);
	await page.getByLabelText('What is unlawful, and why?').fill('Copied text.\nSecond line.');
	await page.getByLabelText('Your email address').fill('ada@example.com');
}

function findControl<Control extends HTMLElement>(selector: string): Control {
	const control = document.querySelector<Control>(selector);
	if (!control) throw new Error(`${selector} is missing`);
	return control;
}

function submitButton() {
	return page.getByRole('button', { name: 'Send report' });
}

describe('report page without a form', () => {
	it('shows the contact links and no deadlines', async () => {
		await openReport(WITH_EMAIL_AND_URL);

		const main = query('main');
		expect(main.querySelector('form')).toBeNull();
		const email = main.querySelector<HTMLAnchorElement>('a[href^="mailto:"]');
		expect(email?.href).toBe('mailto:reports@operator.example');
		expect(email?.textContent).toBe('Email the operator');
		const form = main.querySelector<HTMLAnchorElement>('a[target="_blank"]');
		expect(form?.textContent?.trim()).toBe("Open the operator's report form (opens in a new tab)");
		expect(form?.href).toBe('https://operator.example/report');
		expect(form?.rel).toBe('external noopener noreferrer');
		expect(main.querySelector('h1')?.textContent).toBe('Report content');
		expect(main.textContent).not.toMatch(DEADLINE_WORDING);
	});

	it('says so when no contact is configured', async () => {
		await openReport(WITHOUT_CONTACT);

		const main = query('main');
		expect(main.textContent).toContain(
			'The operator of this installation has not published a contact for reports yet.'
		);
		expect(main.querySelector('a[href^="mailto:"]')).toBeNull();
		expect(main.textContent).toContain('What to include');
		expect(main.textContent).not.toMatch(DEADLINE_WORDING);
	});

	it('keeps the explanation visible when the contact cannot be loaded', async () => {
		await openReport({ status: 'unavailable' });

		const main = query('main');
		expect(main.textContent).toContain('The contact for reports could not be loaded');
		expect(main.textContent).toContain('Who handles reports');
		expect(main.textContent).not.toMatch(DEADLINE_WORDING);
	});
});

describe('report form', () => {
	it('submits the report and moves focus to the confirmation', async () => {
		await openReport(WITH_FORM);
		const send = stubReportApi(201, { case_reference: CASE_REFERENCE });

		await fillForm();
		await submitButton().click();

		const heading = query('h3');
		await vi.waitFor(() => expect(document.activeElement).toBe(heading));
		expect(heading.textContent).toBe('Your report was sent.');
		const main = query('main');
		expect(main.textContent).toContain(`Your case reference is ${CASE_REFERENCE}.`);
		expect(main.textContent).toContain('You will not receive a confirmation email.');
		expect(main.querySelector('form')).toBeNull();
		expect(main.textContent).not.toMatch(DEADLINE_WORDING);
		const [path, init] = send.mock.calls[0];
		expect(path).toBe('/api/v1/reports');
		expect(JSON.parse(init?.body as string)).toEqual({
			category: 'copyright',
			target_url: ADDRESS,
			description: 'Copied text.\nSecond line.',
			contact_email: 'ada@example.com'
		});
	});

	it('keeps the contact alternative and prefills the address', async () => {
		await openReport(WITH_FORM, ADDRESS);

		expect(findControl<HTMLInputElement>('input[name="target_url"]').value).toBe(ADDRESS);
		expect(query('main').querySelector('a[href^="mailto:"]')).not.toBeNull();
	});

	it('sends the preselected comment as the target and names it in the form', async () => {
		const target: ReportTarget = { type: 'comment', id: COMMENT_ID };
		await openReport(WITH_FORM, ADDRESS, target);
		const send = stubReportApi(201, { case_reference: CASE_REFERENCE });

		expect(query('main form').textContent).toContain('You are reporting a comment');
		await fillForm();
		await submitButton().click();

		await vi.waitFor(() => expect(send).toHaveBeenCalled());
		expect(JSON.parse(send.mock.calls[0][1]?.body as string)).toMatchObject({ target });
	});

	it('drops the preselected target when the address changes', async () => {
		await openReport(WITH_FORM, `${ADDRESS}-other`, { type: 'account', id: COMMENT_ID });
		const send = stubReportApi(201, { case_reference: CASE_REFERENCE });

		expect(query('main form').textContent).toContain('also names the item');
		await fillForm();
		expect(query('main form').textContent).not.toContain('also names the item');
		await submitButton().click();

		await vi.waitFor(() => expect(send).toHaveBeenCalled());
		expect(JSON.parse(send.mock.calls[0][1]?.body as string)).not.toHaveProperty('target');
	});

	it('sends the report without a target the server rejected', async () => {
		await openReport(WITH_FORM, ADDRESS, { type: 'comment', id: COMMENT_ID });
		const send = stubReportApi(400, {
			error: { code: 'invalid_report', details: { field: 'target' } }
		});

		await fillForm();
		await submitButton().click();
		await vi.waitFor(() => expect(query('main form').textContent).toContain('no longer be found'));
		await submitButton().click();

		await vi.waitFor(() => expect(send).toHaveBeenCalledTimes(2));
		expect(JSON.parse(send.mock.calls[1][1]?.body as string)).not.toHaveProperty('target');
	});

	it('sends no target and no hint without a preselection', async () => {
		await openReport(WITH_FORM);
		const send = stubReportApi(201, { case_reference: CASE_REFERENCE });

		expect(query('main form').textContent).not.toContain('You are reporting a comment');
		await fillForm();
		await submitButton().click();

		await vi.waitFor(() => expect(send).toHaveBeenCalled());
		expect(JSON.parse(send.mock.calls[0][1]?.body as string)).not.toHaveProperty('target');
	});

	it('shows client-side errors and focuses the first invalid field', async () => {
		await openReport(WITH_FORM);
		const send = stubReportApi(201, { case_reference: CASE_REFERENCE });

		await submitButton().click();

		expect(send).not.toHaveBeenCalled();
		const form = query('main form');
		expect(form.textContent).toContain('Choose a type of report.');
		expect(form.textContent).toContain('Enter the address of the content.');
		await vi.waitFor(() =>
			expect(document.activeElement).toBe(form.querySelector('input[type="radio"]'))
		);
	});

	it('maps a field error of the server onto the field and keeps the entries', async () => {
		await openReport(WITH_FORM);
		stubReportApi(400, {
			error: { code: 'invalid_report', message: '', details: { field: 'description' } }
		});

		await fillForm();
		await submitButton().click();

		const description = findControl<HTMLTextAreaElement>('main textarea');
		await vi.waitFor(() => expect(description.getAttribute('aria-invalid')).toBe('true'));
		expect(description.value).toBe('Copied text.\nSecond line.');
		expect(query('main form').textContent).toContain('This entry was not accepted.');
		expect(document.activeElement).toBe(description);
		expect(findControl<HTMLInputElement>('input[name="target_url"]').value).toBe(ADDRESS);
	});

	it('explains a rate limit and keeps the form', async () => {
		await openReport(WITH_FORM);
		stubReportApi(429, { error: { code: 'rate_limited', message: '' } });

		await fillForm();
		await submitButton().click();

		await vi.waitFor(() =>
			expect(query('[role="alert"]').textContent).toContain(
				'Too many reports from your network. Try again later.'
			)
		);
		expect(query('main form')).toBeTruthy();
	});

	it('falls back to the contact when reports are unavailable', async () => {
		await openReport(WITH_FORM);
		stubReportApi(503, { error: { code: 'reports_unavailable', message: '' } });

		await fillForm();
		await submitButton().click();

		await vi.waitFor(() => expect(query('main').querySelector('form')).toBeNull());
		expect(query('main').textContent).toContain('The report form is not available right now.');
		expect(query('main').querySelector('a[href^="mailto:"]')).not.toBeNull();
	});

	it('sends a report only once when submitted twice', async () => {
		await openReport(WITH_FORM);
		let finish: (response: Response) => void = () => undefined;
		const send = vi.fn<typeof fetch>(() => new Promise<Response>((resolve) => (finish = resolve)));
		vi.stubGlobal('fetch', send);

		await fillForm();
		const form = findControl<HTMLFormElement>('main form');
		form.requestSubmit();
		form.requestSubmit();
		form.requestSubmit();

		await vi.waitFor(() => expect(send).toHaveBeenCalledTimes(1));
		expect(query('main button[type="submit"]').getAttribute('aria-disabled')).toBe('true');
		finish(Response.json({ case_reference: CASE_REFERENCE }, { status: 201 }));
		await vi.waitFor(() => expect(query('h3').textContent).toBe('Your report was sent.'));
		expect(send).toHaveBeenCalledTimes(1);
	});
});
