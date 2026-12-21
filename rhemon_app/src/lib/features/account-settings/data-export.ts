// SPDX-License-Identifier: AGPL-3.0-only

import { describeErrorResponse, readBody, type ApiOutcome, type ApiPath } from '#lib/api/client.ts';

const EXPORT_PATH: ApiPath = '/api/v1/account/export';
const REVOKE_DELAY_MS = 60_000;

export async function loadAccountExport(signal?: AbortSignal): Promise<ApiOutcome<Blob>> {
	try {
		const response = await fetch(EXPORT_PATH, {
			cache: 'no-store',
			credentials: 'same-origin',
			headers: { Accept: 'application/json' },
			signal
		});
		if (response.ok) return { ok: true, value: await response.blob() };
		const body = await readBody(response);
		const retryAfter = response.headers.get('Retry-After');
		return { ok: false, failure: describeErrorResponse(response.status, body, retryAfter) };
	} catch {
		return { ok: false, failure: { kind: 'unreachable' } };
	}
}

export function saveExportFile(file: Blob, username: string): void {
	const address = URL.createObjectURL(file);
	const link = document.createElement('a');
	link.href = address;
	link.download = `rhemon-export-${username}.json`;
	link.click();
	setTimeout(() => URL.revokeObjectURL(address), REVOKE_DELAY_MS);
}
