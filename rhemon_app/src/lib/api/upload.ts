// SPDX-License-Identifier: AGPL-3.0-only

import { describeErrorResponse, type ApiPath, type ApiResult } from './client.ts';

export interface UploadOptions {
	headers: Readonly<Record<string, string>>;
	signal: AbortSignal;
	onProgress: (sentBytes: number) => void;
}

const UNREACHABLE: ApiResult = { ok: false, failure: { kind: 'unreachable' } };

function readJson(text: string): unknown {
	try {
		return JSON.parse(text) as unknown;
	} catch {
		return null;
	}
}

export function uploadApiFile(
	path: ApiPath,
	file: Blob,
	options: UploadOptions
): Promise<ApiResult> {
	const { headers, signal, onProgress } = options;
	if (signal.aborted) return Promise.resolve(UNREACHABLE);
	return new Promise((resolve) => {
		const request = new XMLHttpRequest();
		const abort = () => request.abort();
		const settle = (result: ApiResult) => {
			signal.removeEventListener('abort', abort);
			resolve(result);
		};
		request.open('POST', path);
		request.setRequestHeader('Accept', 'application/json');
		for (const [name, value] of Object.entries(headers)) request.setRequestHeader(name, value);
		request.upload.addEventListener('progress', (event) => onProgress(event.loaded));
		request.addEventListener('load', () => {
			const body = readJson(request.responseText);
			const { status } = request;
			settle(
				status >= 200 && status < 300
					? { ok: true, body }
					: {
							ok: false,
							failure: describeErrorResponse(status, body, request.getResponseHeader('Retry-After'))
						}
			);
		});
		request.addEventListener('error', () => settle(UNREACHABLE));
		request.addEventListener('abort', () => settle(UNREACHABLE));
		signal.addEventListener('abort', abort, { once: true });
		request.send(file);
	});
}
