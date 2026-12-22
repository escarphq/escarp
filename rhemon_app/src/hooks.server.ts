// SPDX-License-Identifier: AGPL-3.0-only

import type { RequestEvent } from '@sveltejs/kit';
import type { Handle, HandleFetch } from '@sveltejs/kit/hooks';
import { RHEMON_API_URL } from '$app/env/private';
import { RHEMON_STUDIO_ENABLED } from '$app/env/public';
import { isPrivate } from '#lib/features/instance-access/instance.ts';
import { isEditorPath, isStudioPath } from '#lib/features/studio/studio-route.ts';
import { findPathLocale } from '#lib/i18n/path-locale.ts';
import { m } from '#lib/paraglide/messages.js';
import { cookieName, getTextDirection, type Locale } from '#lib/paraglide/runtime.js';
import { paraglideMiddleware } from '#lib/paraglide/server.js';
import { loadInstanceSettings, selectSessionCookies } from '#lib/server/instance-access.ts';
import { pageRateLimit } from '#lib/server/page-rate-limit.ts';

const LANGUAGE_PLACEHOLDER = '%rhemon.lang%';
const TEXT_DIRECTION_PLACEHOLDER = '%rhemon.dir%';
const NOSCRIPT_PLACEHOLDER = '%rhemon.noscript%';
const ACCESS_PLACEHOLDER = '%rhemon.access%';
const UNKNOWN_ACCESS = 'unknown';
const UNSHARED_RESPONSE = 'private, no-store';
const API_PATH_PREFIX = '/api/';
const PUBLIC_API_METHODS: ReadonlySet<string> = new Set(['GET', 'HEAD']);
const UPSTREAM_TIMEOUT = { status: 504, code: 'upstream_timeout' };
const UPSTREAM_UNREACHABLE = { status: 502, code: 'upstream_unreachable' };
const UPSTREAM_RESPONSE_TOO_LARGE = { status: 502, code: 'upstream_response_too_large' };
const MAX_UPSTREAM_RESPONSE_BYTES = 16 * 1024 * 1024;
const retainedAbortChains = new Set<readonly Request[]>();
const SERIALIZED_API_HEADERS: ReadonlySet<string> = new Set(['content-type', 'retry-after']);

export const handle: Handle = async ({ event, resolve }) => {
	const rateLimited = pageRateLimit.limit(event);
	if (rateLimited) return rateLimited;
	const editor = isEditorPath(event.url.pathname);
	event.locals.instance = loadInstanceSettings(RHEMON_API_URL);
	const response = await paraglideMiddleware(createLocaleRequest(event), ({ locale }) =>
		resolve(event, {
			filterSerializedResponseHeaders: (name) => SERIALIZED_API_HEADERS.has(name),
			transformPageChunk: async ({ html }) => {
				const settings = await event.locals.instance;
				return html
					.replace(LANGUAGE_PLACEHOLDER, locale)
					.replace(TEXT_DIRECTION_PLACEHOLDER, getTextDirection(locale))
					.replace(ACCESS_PLACEHOLDER, settings?.access ?? UNKNOWN_ACCESS)
					.replace(NOSCRIPT_PLACEHOLDER, () =>
						editor ? describeScriptRequirement(event.url.pathname, locale) : ''
					);
			}
		})
	);
	if (editor) response.headers.set('x-robots-tag', 'noindex');
	const settings = await event.locals.instance;
	if (settings === null || isPrivate(settings)) {
		response.headers.set('cache-control', UNSHARED_RESPONSE);
	}
	return response;
};

function escapeHtml(text: string): string {
	return text.replaceAll('&', '&amp;').replaceAll('<', '&lt;').replaceAll('>', '&gt;');
}

function describeScriptRequirement(pathname: string, locale: Locale): string {
	if (!RHEMON_STUDIO_ENABLED) return '';
	const describe = isStudioPath(pathname) ? m.noscript_studio : m.noscript_editor;
	return `<noscript><p>${escapeHtml(describe({}, { locale }))}</p></noscript>`;
}

function createLocaleRequest({ request, url }: RequestEvent): Request {
	const pathLocale = findPathLocale(url.pathname);
	if (pathLocale === undefined) return request;
	return new Request(url, { headers: { cookie: `${cookieName}=${pathLocale}` } });
}

export const handleFetch: HandleFetch = async ({ event, request, fetch }) => {
	const url = new URL(request.url);
	if (
		url.origin !== event.url.origin ||
		!url.pathname.startsWith(API_PATH_PREFIX) ||
		!PUBLIC_API_METHODS.has(request.method)
	) {
		return fetch(request);
	}
	const headers = new Headers();
	const accept = request.headers.get('accept');
	if (accept) headers.set('accept', accept);
	if (isPrivate(await event.locals.instance)) {
		const sessionCookies = selectSessionCookies(event.request.headers.get('cookie'));
		if (sessionCookies) headers.set('cookie', sessionCookies);
	}
	const upstreamRequest = new Request(`${RHEMON_API_URL}${url.pathname}${url.search}`, {
		method: request.method,
		headers,
		credentials: 'omit',
		signal: request.signal
	});
	const abortChain = [request, upstreamRequest];
	retainedAbortChains.add(abortChain);
	try {
		return await readCompleteResponse(await fetch(upstreamRequest));
	} catch {
		return createUpstreamFailure(request.signal.aborted ? UPSTREAM_TIMEOUT : UPSTREAM_UNREACHABLE);
	} finally {
		retainedAbortChains.delete(abortChain);
	}
};

async function readCompleteResponse(response: Response): Promise<Response> {
	if (response.body === null) return response;
	const chunks: Uint8Array[] = [];
	let receivedBytes = 0;
	for await (const chunk of response.body) {
		receivedBytes += chunk.byteLength;
		if (receivedBytes > MAX_UPSTREAM_RESPONSE_BYTES) {
			return createUpstreamFailure(UPSTREAM_RESPONSE_TOO_LARGE);
		}
		chunks.push(chunk);
	}
	return new Response(Buffer.concat(chunks, receivedBytes), response);
}

function createUpstreamFailure({ status, code }: { status: number; code: string }): Response {
	return Response.json(
		{ error: { code, message: 'The API did not answer as expected.' } },
		{ status }
	);
}
