// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { uploadApiFile } from './upload.ts';

class FakeRequest extends EventTarget {
	static last: FakeRequest;
	readonly upload = new EventTarget();
	readonly headers: Record<string, string> = {};
	status = 0;
	responseText = '';
	response: unknown = null;
	responseType = '';
	retryAfter: string | null = null;
	aborted = false;
	sent: unknown;

	constructor() {
		super();
		FakeRequest.last = this;
	}

	open() {}

	setRequestHeader(name: string, value: string) {
		this.headers[name] = value;
	}

	getResponseHeader(name: string) {
		return name.toLowerCase() === 'retry-after' ? this.retryAfter : null;
	}

	send(body: unknown) {
		this.sent = body;
	}

	abort() {
		this.aborted = true;
		this.dispatchEvent(new Event('abort'));
		this.dispatchEvent(new Event('loadend'));
	}

	finish(status: number, body: unknown) {
		this.status = status;
		this.responseText = JSON.stringify(body);
		this.response = this.responseType === 'json' ? body : this.responseText;
		this.dispatchEvent(new Event('load'));
		this.dispatchEvent(new Event('loadend'));
	}

	fail() {
		this.dispatchEvent(new Event('error'));
		this.dispatchEvent(new Event('loadend'));
	}
}

function upload(signal = new AbortController().signal, onProgress = vi.fn()) {
	const headers = { 'Content-Type': 'image/png' };
	return uploadApiFile('/api/v1/media', new Blob(['x']), { headers, signal, onProgress });
}

beforeEach(() => vi.stubGlobal('XMLHttpRequest', FakeRequest));
afterEach(() => vi.unstubAllGlobals());

describe('uploadApiFile', () => {
	it('reports progress and returns the response', async () => {
		const onProgress = vi.fn();
		const result = upload(undefined, onProgress);
		const progress = Object.assign(new Event('progress'), { loaded: 1 });
		FakeRequest.last.upload.dispatchEvent(progress);
		FakeRequest.last.finish(202, { media: 1 });

		expect(await result).toMatchObject({ ok: true, body: { media: 1 } });
		expect(onProgress).toHaveBeenCalledWith(1);
		expect(FakeRequest.last.headers).toMatchObject({ 'Content-Type': 'image/png' });
	});

	it('returns the error of the API', async () => {
		const result = upload();
		FakeRequest.last.retryAfter = '5';
		FakeRequest.last.finish(429, { error: { code: 'rate_limited', message: 'Slow down.' } });
		expect(await result).toMatchObject({
			ok: false,
			failure: { kind: 'error', status: 429, code: 'rate_limited', retryAfterSeconds: 5 }
		});
	});

	it('reports a lost connection', async () => {
		const result = upload();
		FakeRequest.last.fail();
		expect(await result).toMatchObject({ ok: false, failure: { kind: 'unreachable' } });
	});

	it('aborts the request with its signal', async () => {
		const controller = new AbortController();
		const result = upload(controller.signal);
		controller.abort();
		expect(await result).toMatchObject({ ok: false, failure: { kind: 'unreachable' } });
		expect(FakeRequest.last.aborted).toBe(true);
	});
});
