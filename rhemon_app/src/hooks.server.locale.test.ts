// SPDX-License-Identifier: AGPL-3.0-only

import { setTimeout as delay } from 'node:timers/promises';
import type { RequestEvent } from '@sveltejs/kit';
import { render } from 'svelte/server';
import { afterAll, describe, expect, it, vi } from 'vitest';
import granite from '#lib/fixtures/documents/granite.json';
import appTemplate from './app.html?raw';
import type { ArticleDocument as ArticleDocumentData } from '#lib/features/documents/types.ts';
import {
	PSEUDO_LOCALES,
	pseudoTranslate,
	type PseudoLocale
} from '#lib/i18n/testing/pseudo-locales.ts';

const pseudoLocales = await vi.hoisted(async () => {
	const { compilePseudoLocales } = await import('#lib/i18n/testing/pseudo-locales.ts');
	return compilePseudoLocales();
});

vi.mock('@lucide/svelte', () => ({ ImageOff: () => undefined }));
vi.mock('$app/env/private', () => ({ RHEMON_API_URL: 'http://api.internal:8080' }));
vi.mock('#lib/server/instance-access.ts', async (importOriginal) => ({
	...(await importOriginal<typeof import('#lib/server/instance-access.ts')>()),
	loadInstanceSettings: () => Promise.resolve({ access: 'public', registration: 'open' })
}));
vi.mock('#lib/paraglide/messages.js', () => pseudoLocales.load('messages'));
vi.mock('#lib/paraglide/runtime.js', () => pseudoLocales.load('runtime'));
vi.mock('#lib/paraglide/server.js', () => pseudoLocales.load('server'));

const { handle, handleFetch } = await import('./hooks.server.ts');
const { default: ThemeSelector } = await import('#lib/components/ui/ThemeSelector.svelte');
const { NAVIGATION_ITEMS } = await import('#lib/components/shell/navigation.ts');
const { formatRevisionDate } = await import('#lib/features/articles/format.ts');
const { default: ArticleDocument } = await import('#lib/features/reader/ArticleDocument.svelte');

const ORIGIN = 'http://localhost:5173';
const REVISION_DATES: Record<PseudoLocale, string> = {
	en: 'March 4, 2026',
	de: '4. März 2026',
	ar: '4 مارس 2026'
};

afterAll(() => pseudoLocales.remove());

async function openPage(
	headers: Record<string, string>,
	renderBody: (event: RequestEvent) => string | Promise<string> = () => '',
	pathname = '/articles/granite'
): Promise<Response> {
	const url = new URL(pathname, ORIGIN);
	const event = { request: new Request(url, { headers }), url, locals: {} } as RequestEvent;
	return handle({
		event,
		resolve: async (resolvedEvent, options) => {
			const html = appTemplate.replace('%sveltekit.body%', await renderBody(resolvedEvent));
			return new Response(await options?.transformPageChunk?.({ html, done: true }), {
				headers: { 'content-type': 'text/html' }
			});
		}
	});
}

function readDocumentLocale(html: string): string | undefined {
	return /<html [^>]*>/.exec(html)?.[0];
}

describe('handle', () => {
	it.each([
		[
			'the stored choice first',
			{ cookie: 'rhemon-locale=ar', 'accept-language': 'de' },
			'ar',
			'rtl'
		],
		['the browser language next', { 'accept-language': 'fr, de-AT;q=0.8, en;q=0.5' }, 'de', 'ltr'],
		[
			'the browser language for unknown choices',
			{ cookie: 'rhemon-locale=xx', 'accept-language': 'de' },
			'de',
			'ltr'
		],
		['english for unsupported languages', { 'accept-language': 'fr' }, 'en', 'ltr'],
		['english without any preference', {}, 'en', 'ltr']
	])('uses %s', async (_, headers, language, direction) => {
		const response = await openPage(headers);

		expect(readDocumentLocale(await response.text())).toBe(
			`<html lang="${language}" dir="${direction}" data-instance-access="public">`
		);
	});

	it.each([
		['/help', 'de', 'en'],
		['/help/article/create-an-account', 'ar', 'en'],
		['/help/de', 'en', 'de'],
		['/help/de/article/create-an-account', 'ar', 'de']
	])('takes the language of %s from its address', async (pathname, preferred, language) => {
		const headers = { cookie: `rhemon-locale=${preferred}`, 'accept-language': preferred };
		const forwarded: (string | null)[] = [];

		const response = await openPage(
			headers,
			({ request }) => {
				forwarded.push(request.headers.get('cookie'));
				return NAVIGATION_ITEMS[0].label();
			},
			pathname
		);

		const html = await response.text();
		expect(readDocumentLocale(html)).toBe(
			`<html lang="${language}" dir="ltr" data-instance-access="public">`
		);
		expect(html).toContain(pseudoTranslate(language as PseudoLocale, 'Random article'));
		expect(forwarded).toEqual([headers.cookie]);
		expect(response.headers.get('vary')).toBe('Cookie, Accept-Language');
	});

	it.each(['/studio', '/studio/granite'])('shows %s in the chosen language', async (pathname) => {
		const response = await openPage({ cookie: 'rhemon-locale=de' }, () => '', pathname);

		expect(readDocumentLocale(await response.text())).toBe(
			'<html lang="de" dir="ltr" data-instance-access="public">'
		);
	});

	it('keeps shared caches from mixing languages', async () => {
		const response = await openPage({ 'accept-language': 'de' });

		expect(response.headers.get('vary')).toBe('Cookie, Accept-Language');
	});

	it('never stores a detected language', async () => {
		const response = await openPage({ 'accept-language': 'de' });

		expect(response.headers.has('set-cookie')).toBe(false);
	});

	it('renders concurrent requests in their own language', async () => {
		const requests = Array.from({ length: 90 }, (_, index) => ({
			locale: PSEUDO_LOCALES[index % PSEUDO_LOCALES.length] ?? 'en',
			pause: (index * 7) % 11
		}));

		const pages = await Promise.all(
			requests.map(async ({ locale, pause }) => {
				const response = await openPage({ cookie: `rhemon-locale=${locale}` }, async () => {
					await delay(pause);
					const selector = render(ThemeSelector).body;
					await delay(pause);
					const labels = NAVIGATION_ITEMS.map((item) => item.label());
					return [selector, ...labels, formatRevisionDate('2026-03-04T12:00:00Z')].join('\n');
				});
				return { locale, html: await response.text() };
			})
		);

		for (const { locale, html } of pages) {
			expect(html).toContain(`<html lang="${locale}"`);
			expect(html).toContain(`>${pseudoTranslate(locale, 'Dark')}<`);
			expect(html).toContain(`\n${pseudoTranslate(locale, 'Random article')}\n`);
			expect(html).toContain(REVISION_DATES[locale]);
			for (const other of PSEUDO_LOCALES) {
				if (other !== locale && other !== 'en') expect(html).not.toContain(`[${other}]`);
			}
		}
	});

	it('translates only the labels around article content', async () => {
		const results = await Promise.all(
			PSEUDO_LOCALES.map(async (locale) => {
				const forwarded: Request[] = [];
				let content = '';
				await openPage(
					{ cookie: `rhemon-locale=${locale}`, 'accept-language': locale },
					async (event) => {
						const response = await handleFetch({
							event,
							request: new Request('http://localhost:5173/api/v1/articles/granite', {
								headers: event.request.headers
							}),
							fetch: (input) => {
								forwarded.push(input as Request);
								return Promise.resolve(Response.json(granite));
							}
						});
						content = render(ArticleDocument, {
							props: {
								document: (await response.json()) as ArticleDocumentData,
								resolveMedia: () => undefined
							}
						}).body;
						return content;
					}
				);
				return {
					content: content
						.replaceAll(`[${locale}] `, '')
						.replaceAll(`lang="${locale}"`, 'lang="en"')
						.replaceAll('dir="rtl"', 'dir="ltr"'),
					headers: forwarded.map(({ headers }) => [...headers])
				};
			})
		);

		expect(results[0]?.content).toContain('<h1');
		expect(results[0]?.headers).toEqual([[]]);
		expect(results[1]).toEqual(results[0]);
		expect(results[2]).toEqual(results[0]);
	});
});
