// SPDX-License-Identifier: AGPL-3.0-only

import type { ApiFailure, ApiOutcome } from '#lib/api/client.ts';
import type { Account } from '#lib/features/auth/api.ts';
import type { AssetId } from '#lib/features/documents/types.ts';
import type { CredentialsLookup } from '#lib/features/drafts/api.ts';
import type {
	LibraryMedia,
	MediaApi,
	MediaLookup,
	MediaPage,
	MediaQuery
} from '#lib/features/media/library-api.ts';
import { ADA, failWith } from '../drafts/fake-services.ts';
import type { PreviewLoader } from './media-uploads.svelte.ts';

type Operation = keyof MediaApi;

interface StoredMedia {
	owner: string;
	media: LibraryMedia;
}

const PAGE_SIZE = 2;
const CONTENT_TYPES = ['image/jpeg', 'image/png', 'image/webp'];

export function mediaId(number: number): AssetId {
	return `01900000-0000-7000-8000-${String(number).padStart(12, '0')}`;
}

export function createMedia(number: number, changes: Partial<LibraryMedia> = {}): LibraryMedia {
	const id = mediaId(number);
	return {
		id,
		status: 'ready',
		visibility: 'unpublished',
		contentType: 'image/png',
		byteSize: 2048,
		width: 1600,
		height: 900,
		attribution: { description: '', creator: '', sourceUrl: null, license: null, licenseUrl: null },
		failure: null,
		createdAt: '2026-12-19T10:00:00Z',
		releasedAt: null,
		publishedAt: null,
		variants: [{ name: 'w320', url: `/api/v1/media/${id}/variants/w320`, width: 320, height: 180 }],
		...changes
	};
}

export function createFile(name = 'granite.png', type = 'image/png'): File {
	return new File(['granite'], name, { type });
}

export const fakePreviews: PreviewLoader & { active: Set<string> } = {
	active: new Set(),
	create: (file) => {
		const url = `blob:${file.name}`;
		fakePreviews.active.add(url);
		return url;
	},
	measure: () => Promise.resolve({ width: 800, height: 400 }),
	revoke: (url) => fakePreviews.active.delete(url)
};

export class FakeMediaServer implements MediaApi {
	account: Account | null = ADA;
	online = true;
	readonly stored = new Map<AssetId, StoredMedia>();
	readonly calls: Operation[] = [];
	readonly #interruptions = new Map<Operation, (ApiFailure | Promise<void>)[]>();
	#nextUpload = 100;

	add(media: LibraryMedia, owner = ADA.id): LibraryMedia {
		this.stored.set(media.id, { owner, media });
		return media;
	}

	change(id: AssetId, changes: Partial<LibraryMedia>) {
		const stored = this.stored.get(id);
		if (!stored) throw new Error(`Unknown media ${id}`);
		this.stored.set(id, { ...stored, media: { ...stored.media, ...changes } });
	}

	interrupt(operation: Operation, ...interruptions: (ApiFailure | Promise<void>)[]) {
		this.#interruptions.set(operation, interruptions);
	}

	count(operation: Operation): number {
		return this.calls.filter((call) => call === operation).length;
	}

	loadCredentials = async (): Promise<CredentialsLookup> => {
		await Promise.resolve();
		if (!this.online) return { kind: 'failed', failure: { kind: 'unreachable' } };
		if (!this.account) return { kind: 'signed-out' };
		const { account } = this;
		return { kind: 'signed-in', credentials: { account, csrfToken: `csrf-${account.id}` } };
	};

	listOwn: MediaApi['listOwn'] = (query) =>
		this.#respond('listOwn', () => {
			if (!this.account) return failWith(401, 'unauthenticated');
			return this.#page(
				query,
				({ owner, media }) =>
					owner === this.account?.id &&
					(query.status === undefined || media.status === query.status) &&
					(query.visibility === undefined || media.visibility === query.visibility)
			);
		});

	listPublic: MediaApi['listPublic'] = (query) =>
		this.#respond('listPublic', () =>
			this.#page(query, ({ media }) => media.visibility === 'public')
		);

	resolveOwn: MediaApi['resolveOwn'] = (ids) =>
		this.#respond('resolveOwn', () =>
			this.account ? this.#resolve(ids, this.account.id) : failWith(401, 'unauthenticated')
		);

	resolvePublic: MediaApi['resolvePublic'] = (ids) =>
		this.#respond('resolvePublic', () => this.#resolve(ids, undefined));

	upload: MediaApi['upload'] = (csrfToken, file, { signal, onProgress }) =>
		this.#respond('upload', () => {
			const owner = this.#authorize(csrfToken);
			if (typeof owner !== 'string') return owner;
			if (signal.aborted) return { kind: 'unreachable' };
			if (!CONTENT_TYPES.includes(file.type)) return failWith(415, 'unsupported_media_type');
			onProgress(file.size);
			const media = createMedia(this.#nextUpload++, { status: 'pending', variants: [] });
			return { value: this.add(media, owner) };
		});

	updateAttribution: MediaApi['updateAttribution'] = (csrfToken, id, changes) =>
		this.#respond('updateAttribution', () =>
			this.#modify(csrfToken, id, (media) => ({
				...media,
				attribution: { ...media.attribution, ...changes }
			}))
		);

	release: MediaApi['release'] = (csrfToken, id) =>
		this.#respond('release', () =>
			this.#modify(csrfToken, id, (media) => ({ ...media, releasedAt: '2026-12-19T11:00:00Z' }))
		);

	withdrawRelease: MediaApi['withdrawRelease'] = (csrfToken, id) =>
		this.#respond('withdrawRelease', () =>
			this.#modify(csrfToken, id, (media) => ({ ...media, releasedAt: null }))
		);

	delete: MediaApi['delete'] = (csrfToken, id) =>
		this.#respond<true>('delete', () => {
			const owner = this.#authorize(csrfToken);
			if (typeof owner !== 'string') return owner;
			return this.stored.delete(id) ? { value: true } : failWith(404, 'not_found');
		});

	#page({ cursor, search }: MediaQuery, matches: (stored: StoredMedia) => boolean) {
		const found = [...this.stored.values()]
			.filter(matches)
			.map(({ media }) => media)
			.filter(({ attribution }) => attribution.description.includes(search));
		const start = cursor === null ? 0 : Number(cursor);
		const end = start + PAGE_SIZE;
		const page: MediaPage = {
			media: found.slice(start, end),
			nextCursor: end < found.length ? String(end) : null
		};
		return { value: page };
	}

	#resolve(ids: readonly AssetId[], viewer: string | undefined): { value: MediaLookup[] } {
		return {
			value: ids.map((id) => {
				const stored = this.stored.get(id);
				if (!stored || (stored.owner !== viewer && stored.media.visibility !== 'public')) {
					return { id, status: 'missing' };
				}
				if (stored.media.status === 'removed' && stored.owner !== viewer) {
					return { id, status: 'removed' };
				}
				return { id, status: 'available', media: stored.media };
			})
		};
	}

	#authorize(csrfToken: string): string | ApiFailure {
		if (!this.account) return failWith(401, 'unauthenticated');
		if (csrfToken !== `csrf-${this.account.id}`) return failWith(403, 'csrf_token_invalid');
		return this.account.id;
	}

	#modify(csrfToken: string, id: AssetId, change: (media: LibraryMedia) => LibraryMedia) {
		const owner = this.#authorize(csrfToken);
		if (typeof owner !== 'string') return owner;
		const stored = this.stored.get(id);
		if (stored?.owner !== owner) return failWith(404, 'not_found');
		return { value: this.add(change(stored.media), owner) };
	}

	async #respond<T>(
		operation: Operation,
		run: () => { value: T } | ApiFailure
	): Promise<ApiOutcome<T>> {
		this.calls.push(operation);
		const interruption = this.#interruptions.get(operation)?.shift();
		if (interruption instanceof Promise) {
			const result = run();
			await interruption;
			return toOutcome(result);
		}
		await Promise.resolve();
		if (!this.online) return { ok: false, failure: { kind: 'unreachable' } };
		return toOutcome(interruption ?? run());
	}
}

function toOutcome<T>(result: { value: T } | ApiFailure): ApiOutcome<T> {
	return 'value' in result ? { ok: true, value: result.value } : { ok: false, failure: result };
}
