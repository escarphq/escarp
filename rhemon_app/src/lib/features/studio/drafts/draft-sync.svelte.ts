// SPDX-License-Identifier: AGPL-3.0-only

import type { ApiFailure } from '#lib/api/client.ts';
import type { Account } from '#lib/features/auth/api.ts';
import {
	readRequiredConsent,
	type Licence,
	type LicenceConsentState
} from '#lib/features/articles/licence.ts';
import { DEFAULT_TEXT_KIND, type TextKind } from '#lib/features/articles/text-kind.ts';
import { UNDETERMINED_LANGUAGE } from '#lib/features/documents/content-languages.ts';
import type { ArticleDocument } from '#lib/features/documents/types.ts';
import type {
	Credentials,
	DraftApi,
	DraftDiagnostic,
	DraftMetadata,
	DraftResult,
	DraftTarget,
	LoadedDraft,
	Publication,
	SavedDraft
} from '#lib/features/drafts/api.ts';
import type { DocumentLease } from './document-lease.ts';
import { isSameBinding } from './draft-binding.ts';
import {
	hasCode,
	hasStatus,
	hasUncertainOutcome,
	isRedactionRejection,
	isTemporary,
	isUnsupported,
	readDetail
} from './failures.ts';
import {
	articleKey,
	draftKey,
	PROFILE_KEY,
	type LocalDraft,
	type LocalDrafts,
	type PendingChanges,
	type SaveAttempt
} from './local-drafts.ts';
import { isSameDocument } from './same-document.ts';

export const SAVE_DELAY_MS = 2000;
export const SAVE_DEADLINE_MS = 15_000;
export const LOCAL_SAVE_DELAY_MS = 250;
export const RETRY_DELAYS_MS: readonly number[] = [2000, 5000, 10_000, 20_000, 30_000, 60_000];
const MAX_ATTEMPTED_DOCUMENTS = 5;
const FIRST_DRAFT_VERSION = 1;
const HANDOVER_SAVE_LIMIT_MS = 4000;
const MILLISECONDS_PER_SECOND = 1000;

export type SyncPause =
	| { kind: 'signed-out' }
	| { kind: 'other-account' }
	| { kind: 'elsewhere' }
	| { kind: 'conflict'; draft: DraftMetadata }
	| { kind: 'local-copy' }
	| { kind: 'published'; articleId: string | undefined; revisionId: string | undefined }
	| { kind: 'missing' }
	| { kind: 'unsupported' }
	| { kind: 'redacted'; final: boolean };

export interface SyncTrouble {
	failure: ApiFailure;
	retrying: boolean;
}

export type SyncStatus =
	| { kind: 'unchanged' }
	| { kind: 'pending' }
	| { kind: 'saving' }
	| { kind: 'saved'; draft: DraftMetadata }
	| { kind: 'troubled'; trouble: SyncTrouble }
	| { kind: 'paused'; pause: SyncPause };

export type PublishOutcome =
	| { kind: 'published'; publication: Publication }
	| { kind: 'incomplete' }
	| { kind: 'unsaved' }
	| { kind: 'unconfirmed' }
	| { kind: 'licenceRequired'; state: LicenceConsentState }
	| { kind: 'outdated'; headRevisionId: string }
	| { kind: 'failed'; failure: ApiFailure };

export interface SyncStart {
	account: Account;
	key: string;
	target: DraftTarget;
	draft: DraftMetadata | null;
	diagnostics: readonly DraftDiagnostic[];
	licenceConsent?: LicenceConsentState | null;
	redactionGeneration: number;
	unsaved: boolean;
	attempt: SaveAttempt | null;
	pause: SyncPause | null;
	stored: boolean;
	takeOver?: boolean;
	redactionReloaded?: boolean;
}

export interface SyncOptions {
	start: SyncStart;
	api: DraftApi;
	local: LocalDrafts;
	lease: DocumentLease;
	writer: string;
	readDocument: () => ArticleDocument;
	readTitle: () => string;
	isUntouched: () => boolean;
	prepareHandover?: () => void;
	onBound?: (target: DraftTarget, draft: DraftMetadata) => void;
	onSignedIn?: (account: Account) => void;
	onRedacted?: () => void;
}

interface SentChanges {
	target: DraftTarget;
	document: ArticleDocument;
	generation: number;
}

interface PublishRequest {
	version: number;
	summary: string;
	licence?: Licence;
}

function withinLimit(work: Promise<unknown>, milliseconds: number): Promise<unknown> {
	return Promise.race([work, new Promise((resolve) => setTimeout(resolve, milliseconds))]);
}

function isUnreadableDraft(failure: ApiFailure): boolean {
	return isUnsupported(failure) || hasStatus(failure, 404) || hasCode(failure, 'draft_published');
}

function bindingKey(target: DraftTarget, draft: DraftMetadata): string {
	switch (target.kind) {
		case 'new':
			return draftKey(draft.id);
		case 'article':
			return articleKey(target.articleId);
		case 'profile':
			return PROFILE_KEY;
	}
}

export class DraftSync {
	readonly #options: SyncOptions;
	readonly #account: Account;
	readonly #redactionGeneration: number;
	#credentials: Credentials | null = null;
	#key: string;
	#attempt: SaveAttempt | null;
	#active: Promise<void> | null = null;
	#saveTimer: ReturnType<typeof setTimeout> | undefined;
	#storeTimer: ReturnType<typeof setTimeout> | undefined;
	#storing: Promise<void> | null = null;
	#storeAgain = false;
	#firstChangeAt: number | undefined;
	#lastChangeAt = 0;
	#retryAt: number | undefined;
	#failedSaves = 0;
	#disposed = false;
	#publishing = false;
	#detached = false;
	#slugRejection: ApiFailure | null = null;
	#unconfirmed = $state.raw<PublishRequest | null>(null);

	#target = $state.raw<DraftTarget>({
		kind: 'new',
		slug: null,
		language: UNDETERMINED_LANGUAGE
	});
	#draft = $state.raw<DraftMetadata | null>(null);
	#diagnostics = $state.raw<readonly DraftDiagnostic[]>([]);
	#licenceConsent = $state.raw<LicenceConsentState | null>(null);
	#generation = $state(0);
	#savedGeneration = $state(0);
	#storedGeneration = $state(0);
	#storageFailed = $state(false);
	#takeOver: boolean;
	#redactionReloaded: boolean;
	#saving = $state(false);
	#pause = $state.raw<SyncPause | null>(null);
	#trouble = $state.raw<SyncTrouble | null>(null);
	#finished = $state(false);

	constructor(options: SyncOptions) {
		const { start } = options;
		this.#options = options;
		this.#account = start.account;
		this.#redactionGeneration = start.redactionGeneration;
		this.#key = start.key;
		this.#target = start.target;
		this.#draft = start.draft;
		this.#diagnostics = start.diagnostics;
		this.#licenceConsent = start.licenceConsent ?? null;
		this.#attempt = start.attempt;
		this.#pause = start.pause;
		this.#storageFailed = !start.stored;
		this.#takeOver = start.takeOver ?? false;
		this.#redactionReloaded = start.redactionReloaded ?? false;
		if (start.unsaved) {
			this.#generation = 1;
			this.#storedGeneration = start.stored ? 1 : 0;
			this.#markChange();
		}
		options.lease.handle({
			prepareHandover: () => this.#prepareHandover(),
			lost: () => this.#pauseWith({ kind: 'elsewhere' })
		});
		this.#schedule();
	}

	get account(): Account {
		return this.#account;
	}

	get target(): DraftTarget {
		return this.#target;
	}

	get draft(): DraftMetadata | null {
		return this.#draft;
	}

	get diagnostics(): readonly DraftDiagnostic[] {
		return this.#diagnostics;
	}

	get licenceConsent(): LicenceConsentState | null {
		return this.#licenceConsent;
	}

	get pause(): SyncPause | null {
		return this.#pause;
	}

	get unsaved(): boolean {
		return !this.#finished && this.#generation !== this.#savedGeneration;
	}

	get storedLocally(): boolean {
		return !this.#storageFailed && this.#storedGeneration === this.#generation;
	}

	get canBackUp(): boolean {
		return !this.#storageFailed;
	}

	get unconfirmedSummary(): string | undefined {
		return this.#unconfirmed?.summary;
	}

	get publishable(): boolean {
		return this.#pause === null && !this.#finished && (this.#draft !== null || this.unsaved);
	}

	get status(): SyncStatus {
		const pause = this.#pause;
		if (pause) return { kind: 'paused', pause };
		if (this.#saving) return { kind: 'saving' };
		if (this.#trouble) return { kind: 'troubled', trouble: this.#trouble };
		if (this.unsaved) return { kind: 'pending' };
		if (this.#draft) return { kind: 'saved', draft: this.#draft };
		return { kind: 'unchanged' };
	}

	changed() {
		if (this.#finished || this.#disposed || this.#pause?.kind === 'elsewhere') return;
		this.#generation += 1;
		if (this.#isPristine()) {
			this.#savedGeneration = this.#generation;
			this.#firstChangeAt = undefined;
			this.#trouble = null;
			this.#stopSaveTimer();
			this.#storeSoon();
			return;
		}
		this.#markChange();
		if (this.#trouble && !this.#trouble.retrying) this.#trouble = null;
		this.#storeSoon();
		this.#schedule();
	}

	setSlug(slug: string) {
		this.#slugRejection = null;
		if (this.#target.kind !== 'new' || this.#target.slug === slug) return;
		this.#target = { ...this.#target, slug };
		this.changed();
	}

	setLanguage(language: string) {
		if (this.#target.kind === 'article' || this.#target.language === language) return;
		this.#target = { ...this.#target, language };
		this.changed();
	}

	setTextKind(textKind: TextKind) {
		if (this.#target.kind !== 'new' || (this.#target.textKind ?? DEFAULT_TEXT_KIND) === textKind)
			return;
		this.#target = { ...this.#target, textKind };
		this.changed();
	}

	moveToRevision(baseRevisionId: string) {
		if (this.#target.kind === 'new') return;
		this.#target = { ...this.#target, baseRevisionId };
		this.changed();
	}

	async flush(): Promise<boolean> {
		const goal = this.#generation;
		if (this.#active) await this.#active;
		while (this.#savedGeneration < goal && this.#canSave()) {
			await this.#save();
			if (this.#trouble) break;
		}
		return this.#savedGeneration >= goal;
	}

	async storeNow(): Promise<void> {
		clearTimeout(this.#storeTimer);
		this.#storeTimer = undefined;
		if (this.#storing) {
			this.#storeAgain = true;
			return this.#storing;
		}
		this.#storing = this.#storeLatest().finally(() => (this.#storing = null));
		return this.#storing;
	}

	storeBeforeUnload() {
		const record = this.#describeLocalDraft();
		if (record && this.#storedGeneration !== this.#generation) {
			this.#options.local.writeBeforeUnload(record);
		}
		void this.storeNow();
	}

	retryNow() {
		if (!this.#trouble?.retrying) return;
		this.#retryAt = undefined;
		this.#schedule();
	}

	async resume(): Promise<void> {
		const kind = this.#pause?.kind;
		if (kind !== 'signed-out' && kind !== 'other-account') return;
		const lookup = await this.#options.api.loadCredentials();
		if (lookup.kind !== 'signed-in' || this.#pause?.kind !== kind) return;
		this.#pause = null;
		this.#credentials = lookup.credentials;
		if (!this.#acceptAccount(lookup.credentials.account)) return;
		this.#options.onSignedIn?.(lookup.credentials.account);
		this.#schedule();
	}

	overwriteConflict(): Promise<boolean> {
		if (this.#pause?.kind !== 'conflict') return Promise.resolve(false);
		this.#draft = this.#pause.draft;
		return this.#saveAfterDecision();
	}

	saveAsNewDraft(): Promise<boolean> {
		const pause = this.#pause;
		if (pause?.kind !== 'missing' && pause?.kind !== 'published') return Promise.resolve(false);
		if (pause.kind === 'published' && this.#target.kind === 'new') {
			const { articleId, revisionId } = pause;
			if (articleId === undefined || revisionId === undefined) return Promise.resolve(false);
			this.#target = { kind: 'article', articleId, baseRevisionId: revisionId };
		}
		this.#draft = null;
		this.#detached = true;
		return this.#saveAfterDecision();
	}

	async replaceLocalCopy(): Promise<boolean> {
		if (this.#pause?.kind !== 'local-copy') return false;
		await this.#claim(this.#account);
		return this.#saveAfterDecision();
	}

	async discard(): Promise<void> {
		this.#stopSaveTimer();
		clearTimeout(this.#storeTimer);
		this.#finished = true;
		await this.#storing;
		await this.#removeLocalCopy();
	}

	learnLicenceConsent(state: LicenceConsentState) {
		this.#licenceConsent ??= state;
	}

	async publish(summary: string, licence?: Licence): Promise<PublishOutcome> {
		const repeated = this.unsaved ? null : this.#unconfirmed;
		if (this.#isUnchangedTranslation()) {
			this.#generation += 1;
			this.#markChange();
		}
		const saved = await this.flush();
		if (this.#slugRejection) return { kind: 'failed', failure: this.#slugRejection };
		if (!saved || !this.#draft) return { kind: 'unsaved' };
		if (!repeated && this.#diagnostics.length > 0) return { kind: 'incomplete' };
		if (!repeated && !licence && this.#licenceConsent?.required) {
			return { kind: 'licenceRequired', state: this.#licenceConsent };
		}
		const request = repeated ?? { version: this.#draft.version, summary, licence };
		const draft = { id: this.#draft.id, version: request.version };
		this.#publishing = true;
		try {
			const result = await this.#authorized((csrfToken) =>
				this.#options.api.publish(
					csrfToken,
					draft,
					this.#target.kind === 'profile'
						? { kind: 'profile', licence: request.licence }
						: { kind: 'article', summary: request.summary, licence: request.licence }
				)
			);
			if (!result) return { kind: 'unsaved' };
			if (!result.ok) return await this.#rejectPublication(request, result.failure);
			this.#unconfirmed = null;
			await this.discard();
			return { kind: 'published', publication: result.value };
		} finally {
			this.#publishing = false;
			this.#schedule();
		}
	}

	dispose() {
		if (this.#disposed) return;
		this.#disposed = true;
		this.#stopSaveTimer();
		const closing = this.unsaved ? this.storeNow() : this.#removeLocalCopy();
		void closing.finally(() => this.#options.lease.release());
	}

	async #rejectPublication(request: PublishRequest, failure: ApiFailure): Promise<PublishOutcome> {
		if (hasUncertainOutcome(failure)) {
			this.#unconfirmed = request;
			return { kind: 'unconfirmed' };
		}
		if (isTemporary(failure) && this.#unconfirmed) return { kind: 'failed', failure };
		this.#unconfirmed = null;
		const consent = readRequiredConsent(failure);
		if (consent) {
			this.#licenceConsent = consent;
			return { kind: 'licenceRequired', state: consent };
		}
		if (hasCode(failure, 'revision_conflict')) {
			const headRevisionId = readDetail(failure, 'head_revision_id');
			if (headRevisionId !== undefined) return { kind: 'outdated', headRevisionId };
		}
		if (isRedactionRejection(failure)) {
			await this.#handleRedaction();
			return { kind: 'unsaved' };
		}
		if (hasCode(failure, 'draft_conflict') && this.#draft) {
			await this.#reconcile(this.#draft.id);
			return { kind: 'unsaved' };
		}
		return this.#pauseForFailure(failure) ? { kind: 'unsaved' } : { kind: 'failed', failure };
	}

	#isPristine(): boolean {
		if (this.#detached || this.#draft !== null || this.#attempt !== null) return false;
		if (this.#hasNewLanguage()) return false;
		return this.#options.isUntouched();
	}

	#isUnchangedTranslation(): boolean {
		const target = this.#target;
		return target.kind === 'new' && !!target.translationSource && !this.#draft && !this.unsaved;
	}

	#hasNewLanguage(): boolean {
		const { target } = this.#options.start;
		return (
			target.kind !== 'article' &&
			this.#target.kind !== 'article' &&
			target.language !== this.#target.language
		);
	}

	#markChange() {
		this.#lastChangeAt = Date.now();
		this.#firstChangeAt ??= this.#lastChangeAt;
	}

	#canSave(): boolean {
		return !this.#disposed && !this.#finished && this.#pause === null && !this.#publishing;
	}

	#stopSaveTimer() {
		clearTimeout(this.#saveTimer);
		this.#saveTimer = undefined;
	}

	#schedule() {
		this.#stopSaveTimer();
		if (!this.#canSave() || this.#active || !this.unsaved) return;
		if (this.#trouble && !this.#trouble.retrying) return;
		const now = Date.now();
		const firstChangeAt = this.#firstChangeAt ?? now;
		const due = this.#trouble
			? (this.#retryAt ?? now)
			: Math.min(this.#lastChangeAt + SAVE_DELAY_MS, firstChangeAt + SAVE_DEADLINE_MS);
		this.#saveTimer = setTimeout(() => void this.#save(), Math.max(due - now, 0));
	}

	#save(): Promise<void> {
		this.#stopSaveTimer();
		this.#active ??= this.#saveOnce().finally(() => {
			this.#active = null;
			this.#saving = false;
			this.#schedule();
		});
		return this.#active;
	}

	#saveAfterDecision(): Promise<boolean> {
		this.#pause = null;
		this.#trouble = null;
		this.#attempt = null;
		this.#generation += 1;
		this.#markChange();
		return this.flush();
	}

	async #saveOnce(): Promise<void> {
		this.#saving = true;
		const firstChangeAt = this.#firstChangeAt;
		try {
			if (!(await this.#identify())) return;
			if (this.#attempt && !(await this.#settleAttempt(this.#attempt))) return;
			if (!(await this.#ensureBinding())) return;
			await this.#send();
		} catch (error) {
			console.error('The draft could not be saved.', error);
			this.#retryLater({ kind: 'unreachable' });
		} finally {
			if (this.unsaved && this.#trouble) this.#firstChangeAt ??= firstChangeAt;
		}
	}

	async #send(): Promise<void> {
		const { api, readDocument } = this.#options;
		const generation = this.#generation;
		const document = readDocument();
		const target = this.#target;
		const draft = this.#draft;
		const earlier = this.#attempt;
		const otherDrafts = earlier ? earlier.otherDrafts : await this.#listOtherTranslations();
		if (otherDrafts === null) return;
		this.#firstChangeAt = undefined;
		this.#attempt = {
			draft: draft && { id: draft.id, version: draft.version },
			documents: [...(earlier?.documents ?? []), document].slice(-MAX_ATTEMPTED_DOCUMENTS),
			...(target.kind === 'new' && {
				languages: [...(earlier?.languages ?? []), target.language].slice(-MAX_ATTEMPTED_DOCUMENTS)
			}),
			...(otherDrafts && { otherDrafts })
		};
		await this.storeNow();
		if (this.#pause) return;
		const result = await this.#authorized((csrfToken) =>
			draft
				? api.save(csrfToken, draft, target, document, this.#redactionGeneration)
				: api.create(csrfToken, target, document, this.#redactionGeneration)
		);
		if (!result) {
			this.#attempt = earlier;
			return;
		}
		if (result.ok) {
			await this.#acceptSaved(result.value, generation);
			return;
		}
		if (!hasUncertainOutcome(result.failure)) this.#attempt = earlier;
		await this.#rejectSave(result.failure, { target, document, generation });
	}

	async #listOtherTranslations(): Promise<readonly string[] | undefined | null> {
		const target = this.#target;
		if (this.#draft || target.kind !== 'new' || !target.translationSource) return undefined;
		const { revisionId } = target.translationSource;
		const listed = await this.#options.api.list({ kind: 'article' });
		if (!listed.ok) {
			this.#deferFor(listed.failure);
			return null;
		}
		return listed.value
			.filter(({ translationSource }) => translationSource?.revisionId === revisionId)
			.map(({ id }) => id);
	}

	async #acceptSaved(saved: SavedDraft, generation: number): Promise<void> {
		this.#draft = saved.draft;
		this.#diagnostics = saved.diagnostics;
		this.#licenceConsent = saved.licenceConsent ?? this.#licenceConsent;
		this.#savedGeneration = generation;
		this.#attempt = null;
		this.#unconfirmed = null;
		this.#redactionReloaded = false;
		this.#settleTrouble();
		if (bindingKey(this.#target, saved.draft) !== this.#key) await this.#bindTo(saved.draft);
		this.#takeOver = false;
		await this.storeNow();
	}

	async #ensureBinding(): Promise<boolean> {
		const draft = this.#draft;
		if (draft && bindingKey(this.#target, draft) !== this.#key) await this.#bindTo(draft);
		return this.#pause === null;
	}

	#isGone(): boolean {
		return this.#disposed || this.#pause?.kind === 'elsewhere';
	}

	async #bindTo(draft: DraftMetadata): Promise<void> {
		const previousKey = this.#key;
		const key = bindingKey(this.#target, draft);
		if (this.#isGone()) return;
		const takeOver = this.#takeOver;
		this.#takeOver = false;
		if (key !== previousKey) {
			const { lease, local, writer } = this.#options;
			const account = this.#account;
			await this.storeNow();
			const releasePrevious = await lease.move(this.#leaseName(account, key), takeOver);
			if (!releasePrevious) {
				this.#pauseWith({ kind: 'elsewhere' });
				return;
			}
			if (this.#isGone()) {
				releasePrevious();
				lease.release();
				return;
			}
			await this.#storing;
			this.#key = key;
			const claimed = await this.#useStorage(() => local.claim(account.id, key, writer));
			if (claimed?.pending && claimed.writer !== writer) {
				releasePrevious();
				this.#pauseWith({ kind: 'local-copy' });
				if (!this.#disposed) this.#options.onBound?.(this.#target, draft);
				return;
			}
			await this.storeNow();
			await this.#useStorage(() =>
				local.write({
					accountId: account.id,
					key: previousKey,
					writer,
					updatedAt: Date.now(),
					pending: null,
					movedTo: draft.id
				})
			);
			releasePrevious();
		}
		if (!this.#disposed) this.#options.onBound?.(this.#target, draft);
	}

	async #rejectSave(failure: ApiFailure, sent: SentChanges): Promise<void> {
		if (hasUncertainOutcome(failure) || isTemporary(failure)) {
			this.#retryLater(failure);
		} else if (isRedactionRejection(failure)) {
			await this.#handleRedaction();
		} else if (hasCode(failure, 'draft_conflict') && this.#draft) {
			await this.#reconcile(this.#draft.id, sent);
		} else if (hasCode(failure, 'draft_exists')) {
			const draftId = readDetail(failure, 'draft_id');
			if (draftId !== undefined) await this.#reconcile(draftId, sent);
			else this.#stopWith(failure);
		} else if (
			hasCode(failure, 'invalid_slug') &&
			sent.target.kind === 'new' &&
			sent.target.slug !== null
		) {
			this.#withdrawSlug(sent.target.slug, failure);
		} else if (!this.#pauseForFailure(failure)) {
			this.#stopWith(failure);
		}
		await this.storeNow();
	}

	async #handleRedaction(): Promise<void> {
		const final = this.#redactionReloaded;
		this.#pauseWith({ kind: 'redacted', final });
		await this.discard();
		if (!final) this.#options.onRedacted?.();
	}

	#withdrawSlug(rejected: string, failure: ApiFailure) {
		this.#settleTrouble();
		if (this.#target.kind !== 'new' || this.#target.slug !== rejected) return;
		const saved = this.#draft?.slug ?? null;
		this.#target = { ...this.#target, slug: saved === rejected ? null : saved };
		this.#slugRejection = failure;
	}

	async #reconcile(draftId: string, sent?: SentChanges): Promise<void> {
		const loaded = await this.#options.api.load(draftId);
		if (!loaded.ok) {
			this.#deferFor(loaded.failure);
			return;
		}
		const { draft, document, diagnostics, licenceConsent } = loaded.value;
		if (sent && isSameDocument(document, sent.document) && this.#matchesBinding(draft)) {
			await this.#acceptSaved({ draft, diagnostics, licenceConsent }, sent.generation);
			return;
		}
		if (this.#attempt && this.#isOwnAttempt(this.#attempt, draft, document)) {
			await this.#acceptSaved({ draft, diagnostics, licenceConsent }, this.#savedGeneration);
			this.#lastChangeAt = 0;
			this.#firstChangeAt ??= 0;
			return;
		}
		this.#pauseWith({ kind: 'conflict', draft });
	}

	#matchesBinding(draft: DraftMetadata): boolean {
		const target = this.#target;
		const chosen =
			target.kind === 'new' && target.slug === null ? { ...target, slug: draft.slug } : target;
		return isSameBinding(chosen, draft);
	}

	#isOwnAttempt(attempt: SaveAttempt, draft: DraftMetadata, document: ArticleDocument): boolean {
		if (attempt.draft && attempt.draft.id !== draft.id) return false;
		if (draft.version !== (attempt.draft?.version ?? 0) + 1) return false;
		return attempt.documents.some((attempted) => isSameDocument(attempted, document));
	}

	#isCreatedTranslation(attempt: SaveAttempt, { draft, document }: LoadedDraft): boolean {
		if (draft.version !== FIRST_DRAFT_VERSION) return false;
		return attempt.documents.some(
			(attempted, index) =>
				attempt.languages?.[index] === draft.language && isSameDocument(attempted, document)
		);
	}

	async #settleAttempt(attempt: SaveAttempt): Promise<boolean> {
		if (this.#draft) return this.#inspectDraft(attempt, this.#draft.id);
		const { api } = this.#options;
		const target = this.#target;
		const listed = await api.list(
			target.kind === 'article'
				? { articleId: target.articleId }
				: { kind: target.kind === 'profile' ? 'profile' : 'article' }
		);
		if (!listed.ok) return this.#deferFor(listed.failure);
		if (target.kind !== 'new') {
			const [existing] = listed.value;
			return existing === undefined || this.#inspectDraft(attempt, existing.id);
		}
		return this.#findCreatedDraft(attempt, listed.value);
	}

	async #inspectDraft(attempt: SaveAttempt, draftId: string): Promise<boolean> {
		const loaded = await this.#options.api.load(draftId);
		if (!loaded.ok) return this.#deferFor(loaded.failure);
		const { draft } = loaded.value;
		const current = this.#draft;
		if (current?.id === draft.id && current.version === draft.version) return true;
		return this.#adoptAttempt(attempt, loaded.value);
	}

	async #findCreatedDraft(
		attempt: SaveAttempt,
		drafts: readonly DraftMetadata[]
	): Promise<boolean> {
		const root = attempt.documents[0]?.root;
		const source = this.#target.kind === 'new' ? this.#target.translationSource : undefined;
		for (const { id, articleId, translationSource } of drafts) {
			if (articleId !== null || translationSource?.revisionId !== source?.revisionId) continue;
			if (attempt.otherDrafts?.includes(id)) continue;
			const loaded = await this.#options.api.load(id);
			if (loaded.ok) {
				const created = source
					? this.#isCreatedTranslation(attempt, loaded.value)
					: loaded.value.document.root === root;
				if (created) return this.#adoptAttempt(attempt, loaded.value);
			} else if (!isUnreadableDraft(loaded.failure)) {
				return this.#deferFor(loaded.failure);
			}
		}
		return true;
	}

	async #adoptAttempt(attempt: SaveAttempt, loaded: LoadedDraft): Promise<boolean> {
		if (!this.#isOwnAttempt(attempt, loaded.draft, loaded.document)) {
			this.#pauseWith({ kind: 'conflict', draft: loaded.draft });
			return false;
		}
		await this.#acceptSaved(loaded, this.#savedGeneration);
		return this.#pause === null;
	}

	#deferFor(failure: ApiFailure): false {
		if (!this.#pauseForFailure(failure)) this.#retryLater(failure);
		return false;
	}

	async #authorized<T>(
		request: (csrfToken: string) => Promise<DraftResult<T>>
	): Promise<DraftResult<T> | null> {
		const credentials = await this.#identify();
		if (!credentials) return null;
		const result = await request(credentials.csrfToken);
		if (result.ok || !hasCode(result.failure, 'csrf_token_invalid')) return result;
		this.#credentials = null;
		const renewed = await this.#identify();
		return renewed && request(renewed.csrfToken);
	}

	async #identify(): Promise<Credentials | null> {
		if (this.#credentials) return this.#credentials;
		const lookup = await this.#options.api.loadCredentials();
		if (lookup.kind === 'failed') {
			this.#retryLater(lookup.failure);
			return null;
		}
		if (lookup.kind === 'signed-out') {
			this.#pauseWith({ kind: 'signed-out' });
			return null;
		}
		this.#credentials = lookup.credentials;
		return this.#acceptAccount(lookup.credentials.account) ? lookup.credentials : null;
	}

	#acceptAccount(account: Account): boolean {
		if (this.#account.id === account.id) return true;
		this.#pauseWith({ kind: 'other-account' });
		return false;
	}

	async #claim(account: Account): Promise<void> {
		const { local, writer } = this.#options;
		await this.#useStorage(() => local.claim(account.id, this.#key, writer));
		this.#pause = null;
		await this.storeNow();
	}

	#leaseName(account: Account, key: string): string {
		return `${account.id}:${key}`;
	}

	#pauseForFailure(failure: ApiFailure): boolean {
		if (hasStatus(failure, 401)) {
			this.#pauseWith({ kind: 'signed-out' });
		} else if (isUnsupported(failure)) {
			this.#pauseWith({ kind: 'unsupported' });
		} else if (hasCode(failure, 'draft_published')) {
			this.#pauseWith({
				kind: 'published',
				articleId: readDetail(failure, 'article_id'),
				revisionId: readDetail(failure, 'revision_id')
			});
		} else if (hasStatus(failure, 404)) {
			this.#pauseWith({ kind: 'missing' });
		} else {
			return false;
		}
		return true;
	}

	#pauseWith(pause: SyncPause) {
		if (this.#finished || this.#pause?.kind === 'elsewhere') return;
		if (pause.kind === 'signed-out' || pause.kind === 'other-account') this.#credentials = null;
		this.#stopSaveTimer();
		this.#settleTrouble();
		this.#pause = pause;
	}

	#settleTrouble() {
		this.#trouble = null;
		this.#retryAt = undefined;
		this.#failedSaves = 0;
	}

	#retryLater(failure: ApiFailure) {
		const delay = RETRY_DELAYS_MS[Math.min(this.#failedSaves, RETRY_DELAYS_MS.length - 1)];
		const requested = failure.kind === 'error' ? (failure.retryAfterSeconds ?? 0) : 0;
		this.#failedSaves += 1;
		this.#retryAt = Date.now() + Math.max(delay, requested * MILLISECONDS_PER_SECOND);
		this.#trouble = { failure, retrying: true };
	}

	#stopWith(failure: ApiFailure) {
		this.#settleTrouble();
		this.#trouble = { failure, retrying: false };
	}

	async #prepareHandover(): Promise<void> {
		this.#options.prepareHandover?.();
		await this.storeNow();
		if (this.#canSave() || this.#active) {
			await withinLimit(this.flush(), HANDOVER_SAVE_LIMIT_MS);
		}
		this.#stopSaveTimer();
		await this.storeNow();
	}

	#storeSoon() {
		if (this.#storeTimer !== undefined) return;
		this.#storeTimer = setTimeout(() => void this.storeNow(), LOCAL_SAVE_DELAY_MS);
	}

	async #storeLatest(): Promise<void> {
		do {
			this.#storeAgain = false;
			await this.#storeOnce();
		} while (this.#storeAgain);
	}

	async #storeOnce(): Promise<void> {
		const record = this.#describeLocalDraft();
		if (!record) return;
		const generation = this.#generation;
		const owned = await this.#useStorage(() => this.#options.local.write(record));
		if (owned === false) this.#pauseWith({ kind: 'elsewhere' });
		if (owned) this.#storedGeneration = generation;
	}

	#describeLocalDraft(): LocalDraft | undefined {
		const account = this.#account;
		const kind = this.#pause?.kind;
		if (this.#finished || kind === 'elsewhere' || kind === 'local-copy') {
			return undefined;
		}
		return {
			accountId: account.id,
			key: this.#key,
			writer: this.#options.writer,
			updatedAt: Date.now(),
			pending: this.unsaved ? this.#describePending() : null
		};
	}

	#describePending(): PendingChanges {
		const { readDocument, readTitle } = this.#options;
		const draft = this.#draft;
		return {
			target: this.#target,
			draft: draft && { id: draft.id, version: draft.version },
			title: readTitle(),
			document: readDocument(),
			redactionGeneration: this.#redactionGeneration,
			attempt: this.#attempt
		};
	}

	async #removeLocalCopy(): Promise<void> {
		const account = this.#account;
		if (this.#pause?.kind === 'local-copy') return;
		const { local, writer } = this.#options;
		await this.#useStorage(() => local.remove(account.id, this.#key, writer));
	}

	async #useStorage<T>(run: () => Promise<T>): Promise<T | undefined> {
		try {
			const value = await run();
			this.#storageFailed = false;
			return value;
		} catch (error) {
			if (!this.#storageFailed) console.warn('Changes could not be stored in this browser.', error);
			this.#storageFailed = true;
			return undefined;
		}
	}
}
