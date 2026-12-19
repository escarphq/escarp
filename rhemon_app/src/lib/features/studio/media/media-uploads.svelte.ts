// SPDX-License-Identifier: AGPL-3.0-only

import type { ApiFailure } from '#lib/api/client.ts';
import type { AssetId } from '#lib/features/documents/types.ts';
import {
	UPLOAD_CONTENT_TYPES,
	type LibraryMedia,
	type MediaApi
} from '#lib/features/media/library-api.ts';
import type { Size } from '../canvas/viewport.svelte.ts';
import { hasStatus, isTemporary } from '../drafts/failures.ts';
import type { MediaAccess } from './media-access.svelte.ts';
import type { MediaStore } from './media-store.svelte.ts';

export const PARALLEL_UPLOADS = 2;
export const UPLOAD_RETRY_DELAY_MS = 3000;
const MAX_TEMPORARY_FAILURES = 10;
const MILLISECONDS_PER_SECOND = 1000;

export type UploadPhase = 'waiting' | 'sending' | 'processing' | 'failed' | 'finished';

export type UploadProblem =
	| { kind: 'unsupported-type' }
	| { kind: 'rejected'; failure: ApiFailure }
	| { kind: 'not-processed'; media: LibraryMedia | undefined };

export interface UploadOptions {
	onReady?: (media: LibraryMedia) => void;
	onPreview?: (size: Size) => void;
}

export interface PreviewLoader {
	create: (file: File) => string;
	measure: (url: string) => Promise<Size | undefined>;
	revoke: (url: string) => void;
}

export interface MediaUploadsOptions {
	api: MediaApi;
	access: MediaAccess;
	store: MediaStore;
	previews: PreviewLoader;
	onReceived: (id: AssetId) => void;
	onUncertain: () => void;
}

export const browserPreviews: PreviewLoader = {
	create: (file) => URL.createObjectURL(file),
	revoke: (url) => URL.revokeObjectURL(url),
	measure: (url) =>
		new Promise((resolve) => {
			const image = new Image();
			image.onload = () => resolve({ width: image.naturalWidth, height: image.naturalHeight });
			image.onerror = () => resolve(undefined);
			image.src = url;
		})
};

export class MediaUpload {
	readonly file: File;
	readonly previewUrl: string | undefined;
	readonly options: UploadOptions;
	readonly abort = new AbortController();
	phase = $state<UploadPhase>('waiting');
	sentBytes = $state(0);
	problem = $state.raw<UploadProblem | undefined>();
	mediaId = $state<AssetId | undefined>();
	temporaryFailures = 0;

	constructor(file: File, previewUrl: string | undefined, options: UploadOptions) {
		this.file = file;
		this.previewUrl = previewUrl;
		this.options = options;
	}

	get progress(): number {
		return this.file.size === 0 ? 0 : Math.min(this.sentBytes / this.file.size, 1);
	}

	get retryable(): boolean {
		return this.phase === 'failed' && this.problem?.kind === 'rejected';
	}
}

export class MediaUploads {
	readonly #options: MediaUploadsOptions;
	#uploads = $state.raw<readonly MediaUpload[]>([]);
	#retryTimer: ReturnType<typeof setTimeout> | undefined;
	#pausedUntil = 0;

	constructor(options: MediaUploadsOptions) {
		this.#options = options;
	}

	get all(): readonly MediaUpload[] {
		return this.#uploads;
	}

	get unfinished(): boolean {
		return this.#uploads.some(({ phase }) => phase !== 'failed');
	}

	add(file: File, options: UploadOptions = {}): MediaUpload {
		const { previews } = this.#options;
		const supported = UPLOAD_CONTENT_TYPES.includes(file.type);
		const previewUrl = supported ? previews.create(file) : undefined;
		const upload = new MediaUpload(file, previewUrl, options);
		this.#uploads = [upload, ...this.#uploads];
		if (previewUrl === undefined) {
			this.#fail(upload, { kind: 'unsupported-type' });
			return upload;
		}
		void previews.measure(previewUrl).then((size) => {
			if (size && this.#uploads.includes(upload)) options.onPreview?.(size);
		});
		this.resume();
		return upload;
	}

	retry(upload: MediaUpload) {
		if (!upload.retryable) return;
		upload.problem = undefined;
		upload.temporaryFailures = 0;
		upload.phase = 'waiting';
		this.resume();
	}

	dismiss(upload: MediaUpload) {
		if (!this.#uploads.includes(upload)) return;
		upload.abort.abort();
		this.#remove(upload);
		this.resume();
	}

	resume() {
		const wait = this.#pausedUntil - Date.now();
		if (wait > 0) {
			this.#retryTimer ??= setTimeout(() => {
				this.#retryTimer = undefined;
				this.resume();
			}, wait);
			return;
		}
		const sending = this.#uploads.filter(({ phase }) => phase === 'sending').length;
		const waiting = this.#uploads.filter(({ phase }) => phase === 'waiting').toReversed();
		const free = Math.max(PARALLEL_UPLOADS - sending, 0);
		for (const upload of waiting.slice(0, free)) void this.#send(upload);
	}

	dispose() {
		clearTimeout(this.#retryTimer);
		const uploads = this.#uploads;
		this.#uploads = [];
		for (const upload of uploads) {
			upload.abort.abort();
			this.#revokePreview(upload);
		}
	}

	async #send(upload: MediaUpload): Promise<void> {
		const { api, access, store, onReceived } = this.#options;
		upload.phase = 'sending';
		upload.sentBytes = 0;
		const outcome = await access.write((csrfToken) =>
			api.upload(csrfToken, upload.file, {
				signal: upload.abort.signal,
				onProgress: (sentBytes) => (upload.sentBytes = sentBytes)
			})
		);
		if (outcome.ok) {
			const { id } = outcome.value;
			store.absorb([outcome.value], store.tick());
			onReceived(id);
			if (!this.#uploads.includes(upload)) return;
			upload.mediaId = id;
			upload.phase = 'processing';
			store.keepPolling();
			this.resume();
			await this.#awaitProcessing(upload, id);
			return;
		}
		if (this.#uploads.includes(upload)) this.#reject(upload, outcome.failure);
	}

	async #awaitProcessing(upload: MediaUpload, id: AssetId): Promise<void> {
		const media = await this.#options.store.settled(id);
		if (!this.#uploads.includes(upload)) return;
		if (media?.status !== 'ready') {
			this.#fail(upload, { kind: 'not-processed', media });
			return;
		}
		upload.phase = 'finished';
		this.#remove(upload);
		upload.options.onReady?.(media);
	}

	#reject(upload: MediaUpload, failure: ApiFailure) {
		upload.sentBytes = 0;
		if (this.#options.access.state !== 'open') {
			upload.phase = 'waiting';
			return;
		}
		if (isTemporary(failure) && upload.temporaryFailures < MAX_TEMPORARY_FAILURES) {
			upload.temporaryFailures += 1;
			upload.phase = 'waiting';
			const requested = failure.kind === 'error' ? (failure.retryAfterSeconds ?? 0) : 0;
			const delay = Math.max(requested * MILLISECONDS_PER_SECOND, UPLOAD_RETRY_DELAY_MS);
			this.#pausedUntil = Date.now() + delay;
			this.resume();
			return;
		}
		if (failure.kind === 'unreachable' || hasStatus(failure, 408)) this.#options.onUncertain();
		this.#fail(upload, { kind: 'rejected', failure });
		this.resume();
	}

	#fail(upload: MediaUpload, problem: UploadProblem) {
		upload.problem = problem;
		upload.phase = 'failed';
	}

	#remove(upload: MediaUpload) {
		this.#uploads = this.#uploads.filter((other) => other !== upload);
		this.#revokePreview(upload);
	}

	#revokePreview(upload: MediaUpload) {
		if (upload.previewUrl !== undefined) this.#options.previews.revoke(upload.previewUrl);
	}
}
