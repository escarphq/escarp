// SPDX-License-Identifier: AGPL-3.0-only

import type { ApiFailure } from '#lib/api/client.ts';
import type { PublishedArticle } from '#lib/features/articles/api.ts';
import type { Account } from '#lib/features/auth/api.ts';
import { UNDETERMINED_LANGUAGE } from '#lib/features/documents/content-languages.ts';
import type { ArticleDocument } from '#lib/features/documents/types.ts';
import {
	toLicencePayload,
	type Licence,
	type LicenceConsentState
} from '#lib/features/articles/licence.ts';
import type {
	DraftApi,
	DraftDiagnostic,
	DraftMetadata,
	DraftResult,
	DraftTarget,
	Publication,
	SavedDraft,
	TranslationSource
} from '#lib/features/drafts/api.ts';
import type {
	OwnProfileDocument,
	OwnProfileDocumentApi,
	ProfileDocumentChange
} from '#lib/features/profiles/own-document.ts';
import type { DocumentLease, LeaseHandlers } from './document-lease.ts';
import { ownsLocalDraft, type LocalDraft, type LocalDrafts } from './local-drafts.ts';

export const ADA: Account = {
	id: 'account-ada',
	username: 'ada',
	displayName: 'Ada',
	defaultAvatarColor: 0
};
export const BEN: Account = {
	id: 'account-ben',
	username: 'ben',
	displayName: 'Ben',
	defaultAvatarColor: 1
};

interface StoredDraft {
	owner: string;
	draft: DraftMetadata;
	document: ArticleDocument;
	redactionGeneration: number;
}

interface Receipt {
	version: number;
	summary: string;
	publication: Publication;
}

type Operation =
	'create' | 'save' | 'publish' | 'load' | 'list' | 'loadCredentials' | 'changeProfile';
type Interruption = ApiFailure | 'lost-request' | 'lost-response' | Promise<void>;

export function failWith(
	status: number,
	code: string,
	details?: Record<string, unknown>,
	retryAfterSeconds: number | null = null
): ApiFailure {
	return { kind: 'error', status, code, retryAfterSeconds, details };
}

function isCurrentLicence(sent: Licence | undefined, current: Licence): boolean {
	return sent?.key === current.key && sent.termsVersion === current.termsVersion;
}

export class FakeDraftServer implements DraftApi {
	account: Account | null = ADA;
	online = true;
	headRevisionId = 'revision-1';
	redactionGeneration = 0;
	profile: OwnProfileDocument | null = null;
	readonly versions = new Map<string, string>();
	diagnostics: DraftDiagnostic[] = [];
	licenceConsent: LicenceConsentState | null = null;
	readonly licences: unknown[] = [];
	readonly drafts = new Map<string, StoredDraft>();
	readonly calls: Operation[] = [];
	readonly sentGenerations: number[] = [];
	readonly published: ArticleDocument[] = [];
	readonly #receipts = new Map<string, Receipt>();
	readonly #interruptions = new Map<Operation, Interruption[]>();
	#nextId = 1;

	interrupt(operation: Operation, ...interruptions: Interruption[]) {
		this.#interruptions.set(operation, interruptions);
	}

	count(operation: Operation): number {
		return this.calls.filter((call) => call === operation).length;
	}

	find(id: string): StoredDraft {
		const stored = this.drafts.get(id);
		if (!stored) throw new Error(`Unknown draft ${id}`);
		return stored;
	}

	only(): StoredDraft {
		const [stored, ...others] = this.drafts.values();
		if (!stored || others.length > 0) throw new Error(`Found ${this.drafts.size} drafts`);
		return stored;
	}

	changeElsewhere(id: string, document: ArticleDocument) {
		const stored = this.find(id);
		const draft = { ...stored.draft, version: stored.draft.version + 1 };
		this.drafts.set(id, { ...stored, document, draft });
	}

	redact() {
		this.redactionGeneration += 1;
	}

	publishElsewhere(id: string) {
		const stored = this.find(id);
		this.#publish(stored, stored.draft.version, 'elsewhere');
	}

	loadCredentials: DraftApi['loadCredentials'] = async () => {
		this.calls.push('loadCredentials');
		await Promise.resolve();
		if (!this.online) return { kind: 'failed', failure: { kind: 'unreachable' } };
		if (!this.account) return { kind: 'signed-out' };
		const { account } = this;
		return { kind: 'signed-in', credentials: { account, csrfToken: `csrf-${account.id}` } };
	};

	list: DraftApi['list'] = (filter) =>
		this.#respond('list', () => ({
			ok: true,
			value: [...this.drafts.values()]
				.filter(({ owner }) => owner === this.account?.id)
				.map(({ draft }) => draft)
				.filter((draft) => {
					if (filter === undefined) return true;
					return 'articleId' in filter
						? draft.articleId === filter.articleId
						: draft.kind === filter.kind;
				})
		}));

	load: DraftApi['load'] = (id) =>
		this.#respond('load', () => {
			const found = this.#locate(id);
			if ('kind' in found) return { ok: false, failure: found };
			const document = structuredClone(found.document);
			return {
				ok: true,
				value: {
					draft: found.draft,
					document,
					redactionGeneration: found.redactionGeneration,
					diagnostics: this.diagnostics,
					licenceConsent: this.licenceConsent
				}
			};
		});

	create: DraftApi['create'] = (csrfToken, target, document, redactionGeneration) =>
		this.#write('create', csrfToken, (owner) => {
			this.sentGenerations.push(redactionGeneration);
			if (redactionGeneration < this.redactionGeneration) return this.#rejectStale();
			const existing = [...this.drafts.values()].find(
				(stored) =>
					stored.owner === owner &&
					(target.kind === 'article'
						? stored.draft.articleId === target.articleId
						: target.kind === 'profile' && stored.draft.kind === 'profile')
			);
			if (existing) {
				const failure = failWith(409, 'draft_exists', { draft_id: existing.draft.id });
				return { ok: false, failure };
			}
			const draft = this.#describe(`draft-${this.#nextId++}`, 1, target);
			return this.#store({ owner, draft, document, redactionGeneration });
		});

	save: DraftApi['save'] = (csrfToken, { id, version }, target, document, redactionGeneration) =>
		this.#write('save', csrfToken, (owner) => {
			this.sentGenerations.push(redactionGeneration);
			if (redactionGeneration < this.redactionGeneration) return this.#rejectStale();
			const found = this.#requireVersion(id, version);
			if ('kind' in found) return { ok: false, failure: found };
			return this.#store({
				owner,
				draft: this.#describe(id, version + 1, target),
				document,
				redactionGeneration
			});
		});

	publish: DraftApi['publish'] = (csrfToken, { id, version }, request) =>
		this.#write('publish', csrfToken, () => {
			const summary = request.kind === 'article' ? request.summary : '';
			this.licences.push(request.licence);
			const receipt = this.#receipts.get(id);
			if (receipt?.version === version && receipt.summary === summary) {
				return { ok: true, value: receipt.publication };
			}
			const found = this.#requireVersion(id, version);
			if ('kind' in found) return { ok: false, failure: found };
			const { licenceConsent } = this;
			if (licenceConsent?.required && !isCurrentLicence(request.licence, licenceConsent.licence)) {
				const { licence, reason } = licenceConsent;
				const failure = failWith(409, 'licence_consent_required', {
					licence: toLicencePayload(licence),
					reason
				});
				return { ok: false, failure };
			}
			const { articleId, baseRevisionId, kind, language, translationSource } = found.draft;
			if (kind === 'article' && articleId === null && language === UNDETERMINED_LANGUAGE) {
				return { ok: false, failure: failWith(400, 'language_required') };
			}
			const existing = translationSource ? this.versions.get(language) : undefined;
			if (existing !== undefined) {
				const failure = failWith(409, 'translation_exists', { article_id: existing });
				return { ok: false, failure };
			}
			const currentRevisionId =
				kind === 'profile' ? this.profile?.revisionId : articleId && this.headRevisionId;
			if (currentRevisionId && baseRevisionId !== currentRevisionId) {
				const failure = failWith(409, 'revision_conflict', {
					head_revision_id: currentRevisionId
				});
				return { ok: false, failure };
			}
			return { ok: true, value: this.#publish(found, version, summary) };
		});

	readonly profileDocuments: OwnProfileDocumentApi = {
		load: () =>
			this.#respond('load', () => ({
				ok: true,
				value: { document: this.profile, licenceConsent: this.licenceConsent }
			})),
		setVisibility: (csrfToken, visibility) =>
			this.#changeProfile(csrfToken, (profile) => ({ ...profile, visibility })),
		delete: (csrfToken, revisionId) =>
			this.#changeProfile(csrfToken, (profile) =>
				profile.revisionId === revisionId
					? null
					: failWith(409, 'revision_conflict', { head_revision_id: profile.revisionId })
			)
	};

	async #changeProfile(
		csrfToken: string,
		change: (profile: OwnProfileDocument) => OwnProfileDocument | ApiFailure | null
	): Promise<ProfileDocumentChange> {
		return this.#write('changeProfile', csrfToken, () => {
			if (!this.profile) return { ok: false, failure: failWith(404, 'not_found') };
			const changed = change(this.profile);
			if (changed && 'kind' in changed) return { ok: false, failure: changed };
			this.profile = changed;
			return { ok: true, value: undefined };
		});
	}

	#publish(stored: StoredDraft, version: number, summary: string): Publication {
		const { draft, document } = stored;
		const publication =
			draft.kind === 'profile'
				? this.#publishProfile(draft, document)
				: this.#publishArticle(draft, document, summary);
		this.published.push(document);
		this.#receipts.set(draft.id, { version, summary, publication });
		this.drafts.delete(draft.id);
		return publication;
	}

	#publishProfile(draft: DraftMetadata, document: ArticleDocument): Publication {
		this.profile = {
			revisionId: `${draft.id}-revision`,
			publishedAt: '2026-12-18T12:00:00Z',
			language: draft.language,
			visibility: 'public',
			document,
			redactionGeneration: this.redactionGeneration
		};
		return { kind: 'profile', profile: this.profile };
	}

	#publishArticle(draft: DraftMetadata, document: ArticleDocument, summary: string): Publication {
		this.headRevisionId = `${draft.id}-revision`;
		const article: PublishedArticle = {
			id: draft.articleId ?? `${draft.id}-article`,
			slug: draft.slug ?? 'granite',
			language: draft.language,
			title: draft.title,
			revision: {
				id: this.headRevisionId,
				parentId: null,
				author: null,
				summary,
				createdAt: '2026-12-18T12:00:00Z'
			},
			document,
			redactionGeneration: this.redactionGeneration,
			translationSource: null,
			textKind: draft.textKind ?? undefined
		};
		if (draft.translationSource) this.versions.set(article.language, article.id);
		return { kind: 'article', article };
	}

	#describe(id: string, version: number, target: DraftTarget): DraftMetadata {
		return {
			id,
			kind: target.kind === 'profile' ? 'profile' : 'article',
			version,
			articleId: target.kind === 'article' ? target.articleId : null,
			baseRevisionId: target.kind === 'new' ? null : target.baseRevisionId,
			slug: target.kind === 'new' ? target.slug : null,
			language: target.kind === 'article' ? 'und' : target.language,
			textKind: target.kind === 'new' ? target.textKind : null,
			translationSource: this.#findTranslationSource(id, target),
			title: 'Granite',
			updatedAt: '2026-12-18T11:00:00Z'
		};
	}

	#findTranslationSource(id: string, target: DraftTarget): TranslationSource | null {
		const stored = this.drafts.get(id);
		if (stored) return stored.draft.translationSource;
		return (target.kind === 'new' && target.translationSource) || null;
	}

	#rejectStale(): { ok: false; failure: ApiFailure } {
		return { ok: false, failure: failWith(409, 'redacted_content') };
	}

	#store(stored: StoredDraft): DraftResult<SavedDraft> {
		this.drafts.set(stored.draft.id, { ...stored, document: structuredClone(stored.document) });
		return {
			ok: true,
			value: {
				draft: stored.draft,
				diagnostics: this.diagnostics,
				licenceConsent: this.licenceConsent
			}
		};
	}

	#locate(id: string): StoredDraft | ApiFailure {
		const receipt = this.#receipts.get(id);
		if (receipt) {
			const { publication } = receipt;
			return failWith(
				409,
				'draft_published',
				publication.kind === 'article'
					? { article_id: publication.article.id, revision_id: publication.article.revision.id }
					: { revision_id: publication.profile.revisionId }
			);
		}
		const stored = this.drafts.get(id);
		return stored && stored.owner === this.account?.id ? stored : failWith(404, 'not_found');
	}

	#requireVersion(id: string, version: number): StoredDraft | ApiFailure {
		const found = this.#locate(id);
		if ('kind' in found || found.draft.version === version) return found;
		return failWith(409, 'draft_conflict', { current_version: found.draft.version });
	}

	#write<T>(
		operation: Operation,
		csrfToken: string,
		run: (owner: string) => DraftResult<T>
	): Promise<DraftResult<T>> {
		return this.#respond(operation, () => {
			if (!this.account) return { ok: false, failure: failWith(401, 'unauthenticated') };
			if (csrfToken !== `csrf-${this.account.id}`) {
				return { ok: false, failure: failWith(403, 'csrf_token_invalid') };
			}
			return run(this.account.id);
		});
	}

	async #respond<T>(operation: Operation, run: () => DraftResult<T>): Promise<DraftResult<T>> {
		this.calls.push(operation);
		const interruption = this.#interruptions.get(operation)?.shift();
		await (interruption instanceof Promise ? interruption : Promise.resolve());
		if (!this.online || interruption === 'lost-request') {
			return { ok: false, failure: { kind: 'unreachable' } };
		}
		if (interruption === 'lost-response') {
			run();
			return { ok: false, failure: { kind: 'unreachable' } };
		}
		if (interruption && !(interruption instanceof Promise)) {
			return { ok: false, failure: interruption };
		}
		return run();
	}
}

export class FakeLocalDrafts implements LocalDrafts {
	available = true;
	stalled = false;
	readonly records = new Map<string, LocalDraft>();

	find(accountId: string, key: string): LocalDraft | undefined {
		return this.records.get(`${accountId} ${key}`);
	}

	read: LocalDrafts['read'] = async (accountId, key) => {
		await this.#access();
		return this.find(accountId, key) ?? null;
	};

	claim: LocalDrafts['claim'] = async (accountId, key, writer) => {
		await this.#access();
		const stored = this.find(accountId, key);
		const claimed = { ...(stored ?? { accountId, key, updatedAt: 0, pending: null }), writer };
		this.records.set(`${accountId} ${key}`, claimed);
		return stored ?? null;
	};

	write: LocalDrafts['write'] = async (draft) => {
		await this.#access();
		if (!ownsLocalDraft(this.find(draft.accountId, draft.key), draft.writer)) return false;
		this.records.set(`${draft.accountId} ${draft.key}`, structuredClone(draft));
		return true;
	};

	writeBeforeUnload: LocalDrafts['writeBeforeUnload'] = (draft) => {
		if (!ownsLocalDraft(this.find(draft.accountId, draft.key), draft.writer)) return;
		this.records.set(`${draft.accountId} ${draft.key}`, structuredClone(draft));
	};

	remove: LocalDrafts['remove'] = async (accountId, key, writer) => {
		await this.#access();
		if (ownsLocalDraft(this.find(accountId, key), writer)) {
			this.records.delete(`${accountId} ${key}`);
		}
	};

	listPending: LocalDrafts['listPending'] = async (accountId) => {
		await this.#access();
		return [...this.records.values()].filter(
			(draft) => draft.accountId === accountId && draft.pending !== null
		);
	};

	async #access() {
		await (this.stalled ? new Promise(() => undefined) : Promise.resolve());
		if (!this.available) throw new Error('Storage is not available.');
	}
}

class FakeLease implements DocumentLease {
	readonly #holders: Map<string, FakeLease>;
	#name: string | undefined;
	#handlers: LeaseHandlers | undefined;

	constructor(holders: Map<string, FakeLease>) {
		this.#holders = holders;
	}

	handle(handlers: LeaseHandlers) {
		this.#handlers = handlers;
	}

	async acquire(name: string): Promise<boolean> {
		await Promise.resolve();
		const holder = this.#holders.get(name);
		if (holder && holder !== this) return false;
		this.release();
		this.#name = name;
		this.#holders.set(name, this);
		return true;
	}

	async takeOver(name: string): Promise<void> {
		const holder = this.#holders.get(name);
		if (holder && holder !== this) await holder.handOver();
		await this.acquire(name);
	}

	async move(name: string, takeOver: boolean): Promise<(() => void) | undefined> {
		const previous = this.#name;
		const holder = this.#holders.get(name);
		if (holder && holder !== this) {
			if (!takeOver) return undefined;
			await holder.handOver();
		}
		this.#name = name;
		this.#holders.set(name, this);
		return () => {
			if (previous !== undefined && this.#holders.get(previous) === this) {
				this.#holders.delete(previous);
			}
		};
	}

	async handOver(): Promise<void> {
		await this.#handlers?.prepareHandover();
		this.release();
		this.#handlers?.lost();
	}

	release() {
		if (this.#name !== undefined) this.#holders.delete(this.#name);
		this.#name = undefined;
	}
}

export class FakeLeases {
	readonly #holders = new Map<string, FakeLease>();

	open(): DocumentLease {
		return new FakeLease(this.#holders);
	}
}
