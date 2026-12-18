// SPDX-License-Identifier: AGPL-3.0-only

import type { Handle, HandleFetch } from '@sveltejs/kit/hooks';
import { ESCARP_API_URL } from '$app/env/private';

const API_PATH_PREFIX = '/api/';
const PUBLIC_API_METHODS: ReadonlySet<string> = new Set(['GET', 'HEAD']);
const UPSTREAM_TIMEOUT = { status: 504, code: 'upstream_timeout' };
const UPSTREAM_UNREACHABLE = { status: 502, code: 'upstream_unreachable' };
const retainedAbortChains = new Set<readonly Request[]>();
const SERIALIZED_API_HEADERS: ReadonlySet<string> = new Set(['content-type', 'retry-after']);

export const handle: Handle = ({ event, resolve }) =>
	resolve(event, {
		filterSerializedResponseHeaders: (name) => SERIALIZED_API_HEADERS.has(name)
	});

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
	const upstreamRequest = new Request(`${ESCARP_API_URL}${url.pathname}${url.search}`, {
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
		return createUpstreamFailure(request.signal.aborted);
	} finally {
		retainedAbortChains.delete(abortChain);
	}
};

async function readCompleteResponse(response: Response): Promise<Response> {
	if (response.body === null) return response;
	return new Response(await response.arrayBuffer(), response);
}

function createUpstreamFailure(timedOut: boolean): Response {
	const { status, code } = timedOut ? UPSTREAM_TIMEOUT : UPSTREAM_UNREACHABLE;
	return Response.json({ error: { code, message: 'The API did not answer.' } }, { status });
}
