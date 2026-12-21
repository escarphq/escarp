// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, describe, expect, it, vi } from 'vitest';
import { loadReportContact, submitReport, type ReportRequest } from './api.ts';

const APP = new URL('https://rhemon.example/report');
const REQUEST: ReportRequest = {
	category: 'copyright',
	targetUrl: 'https://rhemon.example/articles/granite',
	description: 'Copied text',
	contactEmail: 'ada@example.com'
};

function respondWith(status: number, body: unknown) {
	return vi.fn<typeof fetch>(() => Promise.resolve(Response.json(body, { status })));
}

afterEach(() => vi.unstubAllGlobals());

describe('loadReportContact', () => {
	it('requests the contact without credentials', async () => {
		const fetch = respondWith(200, { email: 'reports@rhemon.example', url: null, form: true });

		const result = await loadReportContact(fetch, APP);

		expect(result).toEqual({
			status: 'ready',
			contact: { email: 'reports@rhemon.example', form: true }
		});
		const [path, request] = fetch.mock.calls[0];
		expect(path).toBe('/api/v1/reports/contact');
		expect(request).toMatchObject({ method: 'GET', credentials: 'omit' });
	});

	it('is ready without any contact', async () => {
		expect(await loadReportContact(respondWith(200, { email: null, url: null }), APP)).toEqual({
			status: 'ready',
			contact: { form: false }
		});
	});

	it.each([
		['a server error', respondWith(503, { error: { code: 'x', message: '' } })],
		['a malformed body', respondWith(200, 'text')],
		['a network failure', vi.fn<typeof fetch>(() => Promise.reject(new TypeError('offline')))]
	])('is unavailable after %s', async (_, fetch) => {
		expect(await loadReportContact(fetch, APP)).toEqual({ status: 'unavailable' });
	});
});

describe('submitReport', () => {
	it('adds the target only when one is given', async () => {
		const fetch = respondWith(201, { case_reference: '2026-000042' });
		vi.stubGlobal('fetch', fetch);
		const target = { type: 'comment', id: '01a28e00-0000-7000-8000-0000000000c1' } as const;

		await submitReport({ ...REQUEST, target });
		await submitReport(REQUEST);

		expect(JSON.parse(fetch.mock.calls[0][1]?.body as string)).toMatchObject({ target });
		expect(JSON.parse(fetch.mock.calls[1][1]?.body as string)).not.toHaveProperty('target');
	});

	it('sends the documented JSON body and returns the case reference', async () => {
		const fetch = respondWith(201, { case_reference: '2026-000042' });
		vi.stubGlobal('fetch', fetch);

		const result = await submitReport(REQUEST);

		expect(result).toEqual({ ok: true, value: '2026-000042' });
		const [path, init] = fetch.mock.calls[0];
		expect(path).toBe('/api/v1/reports');
		expect(init?.method).toBe('POST');
		expect(init?.headers).toMatchObject({ 'Content-Type': 'application/json' });
		expect(JSON.parse(init?.body as string)).toEqual({
			category: 'copyright',
			target_url: REQUEST.targetUrl,
			description: 'Copied text',
			contact_email: 'ada@example.com'
		});
	});

	it('rejects a response without a case reference', async () => {
		vi.stubGlobal('fetch', respondWith(201, {}));

		expect(await submitReport(REQUEST)).toMatchObject({ ok: false });
	});

	it('reports failures with their error code', async () => {
		vi.stubGlobal(
			'fetch',
			respondWith(400, {
				error: { code: 'invalid_report', message: '', details: { field: 'description' } }
			})
		);

		expect(await submitReport(REQUEST)).toMatchObject({
			ok: false,
			failure: { code: 'invalid_report', details: { field: 'description' } }
		});
	});
});
