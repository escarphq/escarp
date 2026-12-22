// SPDX-License-Identifier: AGPL-3.0-only

import { isIPv4, isIPv6 } from 'node:net';
import type { RequestEvent } from '@sveltejs/kit';

const BURST_REQUESTS = 30;
const REQUESTS_PER_SECOND = 5;
const MAX_TRACKED_CLIENTS = 10_000;
const WARNING_INTERVAL_MS = 60_000;
const SECOND_MS = 1000;
const REFILL_MS = (BURST_REQUESTS / REQUESTS_PER_SECOND) * SECOND_MS;
const UNLIMITED_PATHS = ['/api', '/_app'];
const IPV4_MAPPED_PREFIX = '::ffff:';
const IPV6_GROUP_COUNT = 8;
const IPV6_NETWORK_GROUP_COUNT = 4;
const HEXADECIMAL = 16;

type PageRequest = Pick<RequestEvent, 'url' | 'isSubRequest' | 'getClientAddress'>;

type UnlimitedReason = 'clientAddressUnavailable' | 'clientTableFull';

interface Bucket {
	tokens: number;
	updatedAt: number;
}

function isUnderPath(pathname: string, path: string): boolean {
	return pathname === path || pathname.startsWith(`${path}/`);
}

function isLimited({ url, isSubRequest }: PageRequest): boolean {
	return !isSubRequest && !UNLIMITED_PATHS.some((path) => isUnderPath(url.pathname, path));
}

function countIpv6Groups(groups: readonly string[]): number {
	return groups.reduce((count, group) => count + (isIPv4(group) ? 2 : 1), 0);
}

function findIpv6Network(address: string): string {
	const [head, tail] = address.split('::');
	const headGroups = head ? head.split(':') : [];
	const tailGroups = tail ? tail.split(':') : [];
	const missingGroups =
		IPV6_GROUP_COUNT - countIpv6Groups(headGroups) - countIpv6Groups(tailGroups);
	const groups = [
		...headGroups,
		...Array<string>(Math.max(missingGroups, 0)).fill('0'),
		...tailGroups
	];
	const network = groups
		.slice(0, IPV6_NETWORK_GROUP_COUNT)
		.map((group) => Number.parseInt(group, HEXADECIMAL).toString(HEXADECIMAL));
	return `${network.join(':')}::/64`;
}

export function findClientGroup(address: string): string {
	const withoutZone = address.split('%')[0];
	const lowercase = withoutZone.toLowerCase();
	if (lowercase.startsWith(IPV4_MAPPED_PREFIX)) {
		const mapped = lowercase.slice(IPV4_MAPPED_PREFIX.length);
		if (isIPv4(mapped)) return mapped;
	}
	return isIPv6(lowercase) ? findIpv6Network(lowercase) : lowercase;
}

function refill({ tokens, updatedAt }: Bucket, now: number): number {
	return Math.min(BURST_REQUESTS, tokens + ((now - updatedAt) / SECOND_MS) * REQUESTS_PER_SECOND);
}

function createRateLimitResponse(retryAfterSeconds: number): Response {
	return new Response(null, {
		status: 429,
		headers: { 'retry-after': String(retryAfterSeconds) }
	});
}

export class PageRateLimit {
	readonly #buckets = new Map<string, Bucket>();
	readonly #warnedAt = new Map<UnlimitedReason, number>();
	readonly #capacity: number;

	constructor(capacity = MAX_TRACKED_CLIENTS) {
		this.#capacity = capacity;
	}

	limit(request: PageRequest): Response | undefined {
		if (!isLimited(request)) return undefined;
		const client = this.#findClient(request);
		if (client === undefined) return undefined;
		const retryAfterSeconds = this.#takeToken(client);
		return retryAfterSeconds === undefined ? undefined : createRateLimitResponse(retryAfterSeconds);
	}

	#findClient({ getClientAddress }: PageRequest): string | undefined {
		try {
			return findClientGroup(getClientAddress());
		} catch {
			this.#warn('clientAddressUnavailable');
			return undefined;
		}
	}

	#takeToken(client: string): number | undefined {
		const now = performance.now();
		const bucket = this.#buckets.get(client);
		if (!bucket && !this.#makeRoom(now)) {
			this.#warn('clientTableFull');
			return undefined;
		}
		const tokens = bucket ? refill(bucket, now) : BURST_REQUESTS;
		this.#buckets.delete(client);
		if (tokens < 1) {
			this.#buckets.set(client, { tokens, updatedAt: now });
			return Math.ceil((1 - tokens) / REQUESTS_PER_SECOND);
		}
		this.#buckets.set(client, { tokens: tokens - 1, updatedAt: now });
		return undefined;
	}

	#makeRoom(now: number): boolean {
		for (const [client, bucket] of this.#buckets) {
			if (this.#buckets.size < this.#capacity) break;
			if (now - bucket.updatedAt < REFILL_MS) break;
			this.#buckets.delete(client);
		}
		return this.#buckets.size < this.#capacity;
	}

	#warn(reason: UnlimitedReason) {
		const now = performance.now();
		const warnedAt = this.#warnedAt.get(reason);
		if (warnedAt !== undefined && now - warnedAt < WARNING_INTERVAL_MS) return;
		this.#warnedAt.set(reason, now);
		console.warn('Page requests were admitted without a rate limit.', { reason });
	}
}

export const pageRateLimit = new PageRateLimit();
