// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { findClientGroup, PageRateLimit } from './page-rate-limit.ts';

const APP_ORIGIN = 'https://rhemon.test';

let now = 0;

function createRequest(path = '/articles/granite', address = '192.0.2.1', isSubRequest = false) {
	return {
		url: new URL(`${APP_ORIGIN}${path}`),
		isSubRequest,
		getClientAddress: () => address
	};
}

function sendRequests(limit: PageRateLimit, count: number, request = createRequest()) {
	return Array.from({ length: count }, () => limit.limit(request));
}

describe('PageRateLimit', () => {
	beforeEach(() => {
		now = 0;
		vi.spyOn(performance, 'now').mockImplementation(() => now);
	});

	afterEach(() => void vi.restoreAllMocks());

	it('admits a burst and then rejects without a body', async () => {
		const limit = new PageRateLimit();

		expect(sendRequests(limit, 30)).toEqual(Array(30).fill(undefined));
		const rejection = limit.limit(createRequest());

		expect(rejection?.status).toBe(429);
		expect(rejection?.headers.get('retry-after')).toBe('1');
		expect(await rejection?.text()).toBe('');
	});

	it('refills five requests per second', () => {
		const limit = new PageRateLimit();
		sendRequests(limit, 30);

		now = 1000;

		expect(sendRequests(limit, 5)).toEqual(Array(5).fill(undefined));
		expect(limit.limit(createRequest())?.status).toBe(429);
	});

	it('rounds the waiting time up to whole seconds', () => {
		const limit = new PageRateLimit();
		sendRequests(limit, 30);
		now = 199;

		expect(limit.limit(createRequest())?.headers.get('retry-after')).toBe('1');
		now = 200;
		expect(limit.limit(createRequest())).toBeUndefined();
	});

	it('counts data requests but not api, asset and internal requests', () => {
		const limit = new PageRateLimit();
		sendRequests(limit, 30, createRequest('/articles/granite/__data.json'));

		expect(limit.limit(createRequest('/api/v1/articles'))).toBeUndefined();
		expect(limit.limit(createRequest('/_app/immutable/entry/start.js'))).toBeUndefined();
		expect(limit.limit(createRequest('/articles/basalt', '192.0.2.1', true))).toBeUndefined();
		expect(limit.limit(createRequest('/articles/basalt'))?.status).toBe(429);
	});

	it('limits each client address on its own', () => {
		const limit = new PageRateLimit();
		sendRequests(limit, 30);

		expect(limit.limit(createRequest('/', '192.0.2.2'))).toBeUndefined();
	});

	it('shares one limit within an IPv6 /64 network', () => {
		const limit = new PageRateLimit();
		sendRequests(limit, 30, createRequest('/', '2001:db8:1:2::1'));

		expect(limit.limit(createRequest('/', '2001:DB8:1:2:ffff::9'))?.status).toBe(429);
		expect(limit.limit(createRequest('/', '2001:db8:1:3::1'))).toBeUndefined();
	});

	it('treats IPv4-mapped IPv6 addresses as IPv4', () => {
		const limit = new PageRateLimit();
		sendRequests(limit, 30, createRequest('/', '::ffff:192.0.2.1'));

		expect(limit.limit(createRequest('/', '192.0.2.1'))?.status).toBe(429);
		expect(limit.limit(createRequest('/', '::ffff:192.0.2.2'))).toBeUndefined();
	});

	it('admits requests whose client address is unknown and warns once per minute', () => {
		const warn = vi.spyOn(console, 'warn').mockImplementation(() => undefined);
		const limit = new PageRateLimit();
		const request = {
			...createRequest(),
			getClientAddress: () => {
				throw new Error('Address header was requested, but was absent');
			}
		};

		expect(sendRequests(limit, 40, request)).toEqual(Array(40).fill(undefined));
		now = 60_000;
		limit.limit(request);

		expect(warn).toHaveBeenCalledTimes(2);
		expect(warn).toHaveBeenCalledWith(expect.any(String), {
			reason: 'clientAddressUnavailable'
		});
	});

	it('replaces idle clients when the table is full', () => {
		const limit = new PageRateLimit(2);
		sendRequests(limit, 30, createRequest('/', '192.0.2.1'));
		sendRequests(limit, 30, createRequest('/', '192.0.2.2'));

		now = 6000;
		sendRequests(limit, 30, createRequest('/', '192.0.2.3'));

		expect(limit.limit(createRequest('/', '192.0.2.3'))?.status).toBe(429);
		expect(limit.limit(createRequest('/', '192.0.2.2'))).toBeUndefined();
	});

	it('admits new clients without tracking them while the table is full of active ones', () => {
		const warn = vi.spyOn(console, 'warn').mockImplementation(() => undefined);
		const limit = new PageRateLimit(2);
		sendRequests(limit, 30, createRequest('/', '192.0.2.1'));
		sendRequests(limit, 30, createRequest('/', '192.0.2.2'));

		expect(sendRequests(limit, 40, createRequest('/', '192.0.2.3'))).toEqual(
			Array(40).fill(undefined)
		);
		expect(limit.limit(createRequest('/', '192.0.2.1'))?.status).toBe(429);
		expect(warn).toHaveBeenCalledExactlyOnceWith(expect.any(String), {
			reason: 'clientTableFull'
		});
		expect(JSON.stringify(warn.mock.calls)).not.toContain('192.0.2');
	});
});

describe('findClientGroup', () => {
	it('groups IPv6 addresses by their /64 network', () => {
		expect(findClientGroup('2001:db8:0:1:2:3:4:5')).toBe('2001:db8:0:1::/64');
		expect(findClientGroup('::1')).toBe('0:0:0:0::/64');
		expect(findClientGroup('fe80::1%eth0')).toBe('fe80:0:0:0::/64');
		expect(findClientGroup('2001:db8::192.0.2.1')).toBe('2001:db8:0:0::/64');
	});
});
