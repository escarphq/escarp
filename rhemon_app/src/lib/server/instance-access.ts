// SPDX-License-Identifier: AGPL-3.0-only

import {
	readInstanceSettings,
	type InstanceSettings
} from '#lib/features/instance-access/instance.ts';

const INSTANCE_PATH = '/api/v1/instance';
const INSTANCE_TIMEOUT_MS = 5_000;
const SESSION_COOKIE_NAMES: readonly string[] = ['__Host-rhemon_session', 'rhemon_session'];

export async function loadInstanceSettings(
	apiUrl: string,
	fetch: typeof globalThis.fetch = globalThis.fetch
): Promise<InstanceSettings | null> {
	try {
		const response = await fetch(`${apiUrl}${INSTANCE_PATH}`, {
			headers: { accept: 'application/json' },
			signal: AbortSignal.timeout(INSTANCE_TIMEOUT_MS)
		});
		if (!response.ok) {
			console.error('The instance settings could not be read.', { status: response.status });
			return null;
		}
		return readInstanceSettings(await response.json());
	} catch (error: unknown) {
		console.error('The instance settings could not be read.', {
			kind: error instanceof Error ? error.name : typeof error
		});
		return null;
	}
}

export function selectSessionCookies(header: string | null): string | null {
	if (!header) return null;
	const sessionCookies = header
		.split(';')
		.map((cookie) => cookie.trim())
		.filter((cookie) => SESSION_COOKIE_NAMES.some((name) => cookie.startsWith(`${name}=`)));
	return sessionCookies.length > 0 ? sessionCookies.join('; ') : null;
}
