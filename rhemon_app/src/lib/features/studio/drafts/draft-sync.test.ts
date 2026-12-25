// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import granite from '#lib/fixtures/documents/granite.json';
import type { PublishedArticle } from '#lib/features/articles/api.ts';
import { setNodeField } from '#lib/features/documents/operations.ts';
import type { ArticleDocument, NodeId } from '#lib/features/documents/types.ts';
import type { DraftTarget } from '#lib/features/drafts/api.ts';
import { DocumentStore } from '../core/document-store.svelte.ts';
import {
	DraftSync,
	LOCAL_SAVE_DELAY_MS,
	RETRY_DELAYS_MS,
	SAVE_DEADLINE_MS,
	SAVE_DELAY_MS
} from './draft-sync.svelte.ts';
import {
	ADA,
	BEN,
	failWith,
	FakeDraftServer,
	FakeLeases,
	FakeLocalDrafts
} from './fake-services.ts';
import {
	articleKey,
	draftKey,
	newArticleKey,
	PROFILE_KEY,
	type PendingChanges
} from './local-drafts.ts';
import { createNewDocument, type DocumentType } from './new-document.ts';
import { openDocument, type StudioTarget } from './open-document.ts';

const GRANITE = granite as unknown as ArticleDocument;
const ARTICLE: PublishedArticle = {
	id: 'article-1',
	slug: 'granite',
	language: 'en',
	title: 'Granite',
	revision: {
		id: 'revision-1',
		parentId: null,
		author: null,
		summary: '',
		createdAt: '2026-12-18T10:00:00Z'
	},
	document: GRANITE,
	redactionGeneration: 0,
	translationSource: null
};
const ARTICLE_TARGET: StudioTarget = { kind: 'article', article: ARTICLE };
const KEY = articleKey(ARTICLE.id);
const PROFILE_TARGET: StudioTarget = { kind: 'profile' };

let server: FakeDraftServer;
let local: FakeLocalDrafts;
let leases: FakeLeases;
let writers = 0;
let ids = 0;

function findHeading(document: ArticleDocument): NodeId {
	const children = document.nodes[document.root].children as NodeId[];
	return children[0];
}

function readHeading(document: ArticleDocument): string {
	const content = document.nodes[findHeading(document)].content as { text: string }[];
	return content.map(({ text }) => text).join('');
}

async function openWith(target: StudioTarget, takeOver: boolean) {
	const services = {
		api: server,
		profileDocuments: server.profileDocuments,
		local,
		lease: leases.open(),
		writer: `writer-${++writers}`,
		createDocument: (type: DocumentType) => createNewDocument(() => `node-${++ids}`, type)
	};
	const result = await openDocument(target, services, takeOver);
	if (result.kind !== 'ready') services.lease.release();
	return { services, result };
}

async function openKind(target: StudioTarget = ARTICLE_TARGET) {
	return (await openWith(target, false)).result.kind;
}

async function open(
	target: StudioTarget = ARTICLE_TARGET,
	takeOver = false,
	redaction: { reloaded?: boolean; onRedacted?: () => void } = {}
) {
	const { services, result } = await openWith(target, takeOver);
	if (result.kind !== 'ready') throw new Error(`Opened as ${result.kind}`);
	const { document } = result.opening;
	const start = { ...result.opening.start, redactionReloaded: redaction.reloaded };
	const store = new DocumentStore(document);
	const sync = new DraftSync({
		...services,
		start,
		onRedacted: redaction.onRedacted,
		readDocument: () => store.committedDocument,
		readTitle: () => readHeading(store.committedDocument),
		isUntouched: () => !start.unsaved && !store.changed
	});
	store.onChange = () => sync.changed();
	function rename(text: string) {
		const id = findHeading(store.committedDocument);
		const content = [{ type: 'text', text }];
		store.commit({ label: 'Rename', operations: [setNodeField(id, 'content', content)] });
	}
	return { sync, store, rename };
}

async function close(opened: { sync: DraftSync }) {
	opened.sync.dispose();
	await elapse(0);
}

const HANDOVER_WAIT_MS = 5000;

async function elapse(milliseconds: number) {
	await vi.advanceTimersByTimeAsync(milliseconds);
}

function readPendingHeading(accountId: string, key: string): string | undefined {
	const pending = local.find(accountId, key)?.pending;
	return pending ? readHeading(pending.document) : undefined;
}

beforeEach(() => {
	vi.useFakeTimers({ now: new Date('2026-12-18T10:00:00Z') });
	vi.spyOn(console, 'warn').mockImplementation(() => undefined);
	server = new FakeDraftServer();
	local = new FakeLocalDrafts();
	leases = new FakeLeases();
});

afterEach(() => {
	vi.useRealTimers();
	vi.restoreAllMocks();
});

describe('autosave', () => {
	it('creates no draft while nothing changed', async () => {
		const { sync } = await open();
		await elapse(60_000);
		expect(server.count('create')).toBe(0);
		expect(sync.status.kind).toBe('unchanged');
	});

	it('saves two seconds after the last change', async () => {
		const { sync, rename } = await open();
		rename('One');
		await elapse(SAVE_DELAY_MS - 100);
		rename('Two');
		await elapse(SAVE_DELAY_MS - 100);
		expect(server.count('create')).toBe(0);
		expect(sync.status.kind).toBe('pending');
		await elapse(100);
		expect(readHeading(server.only().document)).toBe('Two');
		expect(sync.status).toMatchObject({ kind: 'saved', draft: { version: 1 } });
	});

	it('saves continuous changes after fifteen seconds at the latest', async () => {
		const { rename } = await open();
		for (let time = 0; time < SAVE_DEADLINE_MS; time += 1000) {
			expect(server.count('create')).toBe(0);
			rename(`Change ${time}`);
			await elapse(1000);
		}
		expect(server.count('create')).toBe(1);
	});

	it('keeps changes made while a save is running and saves them next', async () => {
		const { sync, rename } = await open();
		let finish = () => {};
		server.interrupt('create', new Promise<void>((resolve) => (finish = resolve)));
		rename('First');
		await elapse(SAVE_DELAY_MS);
		expect(sync.status.kind).toBe('saving');
		rename('Second');
		await elapse(SAVE_DELAY_MS / 2);
		expect(server.count('create')).toBe(1);
		expect(server.count('save')).toBe(0);
		expect(sync.draft).toBeNull();
		finish();
		await elapse(0);
		expect(readHeading(server.find('draft-1').document)).toBe('First');
		expect(sync.draft?.version).toBe(1);
		await elapse(SAVE_DELAY_MS);
		expect(readHeading(server.only().document)).toBe('Second');
		expect(sync.status).toMatchObject({ kind: 'saved', draft: { version: 2 } });
	});

	it('forgets changes that were undone before the first save', async () => {
		const { sync, store, rename } = await open();
		rename('One');
		store.undo();
		await elapse(60_000);
		expect(server.count('create')).toBe(0);
		expect(sync.status.kind).toBe('unchanged');
		expect(local.find(ADA.id, KEY)?.pending).toBeNull();
	});

	it('keeps undo and redo working across saves and saves their result', async () => {
		const { store, rename } = await open();
		rename('One');
		await elapse(SAVE_DELAY_MS);
		store.undo();
		await elapse(SAVE_DELAY_MS);
		expect(readHeading(server.only().document)).toBe(readHeading(GRANITE));
		store.redo();
		await elapse(SAVE_DELAY_MS);
		expect(readHeading(server.only().document)).toBe('One');
		expect(server.only().draft.version).toBe(3);
	});

	it('sends unknown fields, layouts and media references unchanged', async () => {
		const extended = structuredClone(GRANITE);
		extended.future = { nested: [1, { keep: true }] };
		extended.nodes[findHeading(extended)].futureField = 'kept';
		const { rename } = await open({
			kind: 'article',
			article: { ...ARTICLE, document: extended }
		});
		rename('Renamed');
		await elapse(SAVE_DELAY_MS);
		const expected = structuredClone(extended);
		expected.nodes[findHeading(expected)].content = [{ type: 'text', text: 'Renamed' }];
		expect(server.only().document).toEqual(expected);
		const figures = Object.values(expected.nodes).filter(({ type }) => type === 'figure');
		expect(figures.every(({ media }) => typeof media === 'string')).toBe(true);
		expect(figures.length).toBeGreaterThan(0);
	});
});

describe('failures', () => {
	it('keeps changes in the browser while offline and saves them later', async () => {
		const { sync, rename } = await open();
		server.online = false;
		rename('Offline');
		await elapse(SAVE_DELAY_MS);
		expect(sync.status).toMatchObject({
			kind: 'troubled',
			trouble: { failure: { kind: 'unreachable' }, retrying: true }
		});
		expect(sync.storedLocally).toBe(true);
		expect(readPendingHeading(ADA.id, KEY)).toBe('Offline');

		server.online = true;
		sync.retryNow();
		await elapse(0);
		expect(readHeading(server.only().document)).toBe('Offline');
		expect(local.find(ADA.id, KEY)?.pending).toBeNull();
	});

	it('waits as long as the server asks for', async () => {
		const { sync, rename } = await open();
		server.interrupt('create', failWith(429, 'rate_limited', undefined, 40));
		rename('One');
		await elapse(SAVE_DELAY_MS);
		rename('Two');
		await elapse(39_000);
		expect(server.count('create')).toBe(1);
		await elapse(1000);
		expect(sync.status.kind).toBe('saved');
		expect(readHeading(server.only().document)).toBe('Two');
	});

	it.each([
		[408, 'request_timeout'],
		[429, 'too_many_concurrent_requests']
	])('retries a save the server did not receive (%i %s)', async (status, code) => {
		const { sync, rename } = await open();
		server.interrupt('create', failWith(status, code, undefined, 1));
		rename('One');
		await elapse(SAVE_DELAY_MS);
		expect(sync.status.kind).toBe('troubled');
		await elapse(RETRY_DELAYS_MS[0]);
		expect(sync.status.kind).toBe('saved');
		expect(readHeading(server.only().document)).toBe('One');
	});

	it('stops after a rejected document until the next change', async () => {
		const { sync, rename } = await open();
		server.interrupt('create', failWith(400, 'invalid_frame'));
		rename('One');
		await elapse(120_000);
		expect(server.count('create')).toBe(1);
		expect(sync.status).toMatchObject({ kind: 'troubled', trouble: { retrying: false } });
		rename('Two');
		await elapse(SAVE_DELAY_MS);
		expect(sync.status.kind).toBe('saved');
	});

	it('saves to the server when the browser cannot store changes', async () => {
		local.available = false;
		const { sync, rename } = await open();
		rename('One');
		await elapse(LOCAL_SAVE_DELAY_MS);
		expect(sync.canBackUp).toBe(false);
		await elapse(SAVE_DELAY_MS);
		expect(sync.status.kind).toBe('saved');
	});

	it('recognizes its own save when only the response was lost', async () => {
		const { sync, rename } = await open();
		rename('One');
		await elapse(SAVE_DELAY_MS);
		server.interrupt('save', 'lost-response');
		rename('Two');
		await elapse(SAVE_DELAY_MS);
		expect(sync.status.kind).toBe('troubled');
		rename('Three');
		await elapse(RETRY_DELAYS_MS[0]);
		expect(sync.status).toMatchObject({ kind: 'saved', draft: { version: 3 } });
		expect(readHeading(server.only().document)).toBe('Three');
	});

	it.each(['lost-response', 'lost-request'] as const)(
		'creates one draft of a new article after a %s',
		async (interruption) => {
			const { sync, rename } = await open({ kind: 'new', id: 'n1' });
			server.interrupt('create', interruption);
			rename('New');
			await elapse(SAVE_DELAY_MS);
			rename('Newer');
			await elapse(RETRY_DELAYS_MS[0]);
			expect(sync.status.kind).toBe('saved');
			expect(readHeading(server.only().document)).toBe('Newer');
		}
	);

	it('recognizes its own draft of an article when only the response was lost', async () => {
		const { sync, rename } = await open();
		server.interrupt('create', 'lost-response');
		rename('One');
		await elapse(SAVE_DELAY_MS + RETRY_DELAYS_MS[0]);
		expect(sync.status.kind).toBe('saved');
		expect(server.drafts.size).toBe(1);
	});
});

describe('conflicts', () => {
	async function openConflict() {
		const opened = await open();
		opened.rename('Mine');
		await elapse(SAVE_DELAY_MS);
		server.changeElsewhere('draft-1', { ...GRANITE, other: true });
		opened.rename('Mine again');
		await elapse(SAVE_DELAY_MS);
		return opened;
	}

	it('never overwrites a newer version without a decision', async () => {
		const { sync, rename } = await openConflict();
		expect(sync.status).toMatchObject({ kind: 'paused', pause: { kind: 'conflict' } });
		rename('Mine later');
		await elapse(120_000);
		expect(server.only().document.other).toBe(true);
		expect(readPendingHeading(ADA.id, KEY)).toBe('Mine later');
	});

	it('overwrites only the version the user decided about', async () => {
		const { sync } = await openConflict();
		server.changeElsewhere('draft-1', { ...GRANITE, other: 'newer' });
		expect(await sync.overwriteConflict()).toBe(false);
		expect(sync.pause?.kind).toBe('conflict');
		expect(server.only().document.other).toBe('newer');
		expect(await sync.overwriteConflict()).toBe(true);
		expect(readHeading(server.only().document)).toBe('Mine again');
	});

	it('loads the saved version after the local changes were discarded', async () => {
		const opened = await openConflict();
		await opened.sync.discard();
		await close(opened);
		const reopened = await open();
		expect(reopened.store.committedDocument.other).toBe(true);
		expect(reopened.sync.status.kind).toBe('saved');
	});

	it('saves a draft again that was deleted elsewhere, even after undoing', async () => {
		const { sync, store, rename } = await open();
		rename('One');
		await elapse(SAVE_DELAY_MS);
		server.drafts.clear();
		rename('Two');
		await elapse(SAVE_DELAY_MS);
		expect(sync.pause?.kind).toBe('missing');
		expect(await sync.saveAsNewDraft()).toBe(true);
		store.undo();
		store.undo();
		await elapse(SAVE_DELAY_MS);
		expect(readHeading(server.only().document)).toBe(readHeading(GRANITE));
	});

	it('keeps the original base when a draft was published elsewhere', async () => {
		const { sync, rename } = await open();
		rename('One');
		await elapse(SAVE_DELAY_MS);
		server.publishElsewhere('draft-1');
		rename('Two');
		await elapse(SAVE_DELAY_MS);
		expect(sync.pause?.kind).toBe('published');
		expect(await sync.saveAsNewDraft()).toBe(true);
		expect(server.only().draft.baseRevisionId).toBe('revision-1');
		expect((await sync.publish('')).kind).toBe('outdated');
	});

	it('never saves over a draft the server cannot read', async () => {
		const { sync, rename } = await open();
		rename('One');
		await elapse(SAVE_DELAY_MS);
		server.changeElsewhere('draft-1', { ...GRANITE, other: true });
		server.interrupt('load', failWith(409, 'unsupported_document'));
		rename('Two');
		await elapse(120_000);
		expect(sync.pause?.kind).toBe('unsupported');
		expect(server.count('save')).toBe(1);
		expect(server.only().document.other).toBe(true);
	});
});

describe('redactions', () => {
	const REDACTION_CONFLICT = failWith(409, 'draft_conflict', {
		current_version: 3,
		reason: 'redaction'
	});

	async function saveRejected(redaction: { reloaded?: boolean; onRedacted?: () => void }) {
		const opened = await open(ARTICLE_TARGET, false, redaction);
		opened.rename('One');
		await elapse(SAVE_DELAY_MS);
		server.interrupt('save', REDACTION_CONFLICT);
		opened.rename('Two');
		await elapse(SAVE_DELAY_MS);
		return opened;
	}

	it('discards local copies and reloads once without offering to keep local changes', async () => {
		const onRedacted = vi.fn();
		const { sync } = await saveRejected({ onRedacted });
		expect(sync.pause).toEqual({ kind: 'redacted', final: false });
		expect(onRedacted).toHaveBeenCalledOnce();
		expect(local.find(ADA.id, KEY)).toBeUndefined();
		expect(await sync.overwriteConflict()).toBe(false);
		expect(readHeading(server.only().document)).toBe('One');
	});

	it('pauses on removed content when creating, saving and publishing', async () => {
		const onRedacted = vi.fn();
		const created = await open(ARTICLE_TARGET, false, { onRedacted });
		server.interrupt('create', failWith(409, 'redacted_content'));
		created.rename('One');
		await elapse(SAVE_DELAY_MS);
		expect(created.sync.pause?.kind).toBe('redacted');

		const { sync, rename } = await open(PROFILE_TARGET, false, { onRedacted });
		rename('One');
		await elapse(SAVE_DELAY_MS);
		server.interrupt('publish', failWith(409, 'redacted_content'));
		expect((await sync.publish('')).kind).toBe('unsaved');
		expect(sync.pause?.kind).toBe('redacted');
		expect(onRedacted).toHaveBeenCalledTimes(2);
	});

	it('stops with a final pause when the reloaded draft is rejected again', async () => {
		const onRedacted = vi.fn();
		const { sync, rename } = await open(ARTICLE_TARGET, false, { reloaded: true, onRedacted });
		server.interrupt('create', failWith(409, 'redacted_content'));
		rename('One');
		await elapse(SAVE_DELAY_MS);
		expect(sync.pause).toEqual({ kind: 'redacted', final: true });
		expect(onRedacted).not.toHaveBeenCalled();
		expect(local.find(ADA.id, KEY)).toBeUndefined();
		rename('Two');
		await elapse(120_000);
		expect(server.count('create')).toBe(1);
	});

	it('allows another automatic reload after a successful save', async () => {
		const onRedacted = vi.fn();
		const { sync, rename } = await open(ARTICLE_TARGET, false, { reloaded: true, onRedacted });
		rename('One');
		await elapse(SAVE_DELAY_MS);
		server.interrupt('save', REDACTION_CONFLICT);
		rename('Two');
		await elapse(SAVE_DELAY_MS);
		expect(sync.pause).toEqual({ kind: 'redacted', final: false });
		expect(onRedacted).toHaveBeenCalledOnce();
	});
});

describe('accounts', () => {
	it('never saves changes of one account to another', async () => {
		const { sync, rename } = await open();
		server.account = BEN;
		rename('Ada only');
		await elapse(120_000);
		expect(sync.pause?.kind).toBe('other-account');
		expect(server.drafts.size).toBe(0);
		expect(local.find(BEN.id, KEY)).toBeUndefined();

		server.account = ADA;
		await sync.resume();
		await elapse(0);
		expect(server.only().owner).toBe(ADA.id);
	});

	it('does not save with a session that changed after the first save', async () => {
		const { sync, rename } = await open({ kind: 'new', id: 'n1' });
		rename('One');
		await elapse(SAVE_DELAY_MS);
		server.account = BEN;
		rename('Two');
		await elapse(SAVE_DELAY_MS);
		expect(sync.pause?.kind).toBe('other-account');
		expect(server.only().owner).toBe(ADA.id);
		expect(readHeading(server.only().document)).toBe('One');
	});

	it('does not offer the changes of another account', async () => {
		const first = await open();
		server.online = false;
		first.rename('Ada only');
		await elapse(SAVE_DELAY_MS);
		await close(first);
		server.online = true;
		server.account = BEN;
		const second = await open();
		expect(second.sync.unsaved).toBe(false);
		expect(readHeading(second.store.committedDocument)).toBe(readHeading(GRANITE));
		expect(await local.listPending(BEN.id)).toEqual([]);
	});

	it('does not replace changes another tab stored for a draft it binds to', async () => {
		const key = draftKey('draft-1');
		const elsewhere = {
			target: { kind: 'new', slug: null, language: 'und' } as DraftTarget,
			draft: { id: 'draft-1', version: 1 },
			title: 'Elsewhere',
			document: createNewDocument(() => `node-${++ids}`, 'article'),
			redactionGeneration: 0,
			attempt: null
		};
		local.records.set(`${ADA.id} ${key}`, {
			accountId: ADA.id,
			key,
			writer: 'other',
			updatedAt: 0,
			pending: elsewhere
		});
		const { sync, rename } = await open({ kind: 'new', id: 'n1' });
		rename('Newer');
		await elapse(SAVE_DELAY_MS);
		expect(sync.pause?.kind).toBe('local-copy');
		expect(local.find(ADA.id, key)?.pending?.title).toBe('Elsewhere');
		expect(await sync.replaceLocalCopy()).toBe(true);
		expect(readHeading(server.only().document)).toBe('Newer');
	});

	it('continues after the session expired', async () => {
		const { sync, rename } = await open();
		rename('One');
		await elapse(SAVE_DELAY_MS);
		server.account = null;
		rename('Two');
		await elapse(SAVE_DELAY_MS);
		expect(sync.pause?.kind).toBe('signed-out');
		expect(sync.storedLocally).toBe(true);
		server.account = ADA;
		await sync.resume();
		await elapse(0);
		expect(readHeading(server.only().document)).toBe('Two');
	});
});

describe('reopening', () => {
	it('restores the saved draft', async () => {
		const first = await open();
		first.rename('Saved');
		await elapse(SAVE_DELAY_MS);
		await close(first);
		expect(local.records.size).toBe(0);
		const second = await open();
		expect(readHeading(second.store.committedDocument)).toBe('Saved');
		expect(second.sync.status).toMatchObject({ kind: 'saved', draft: { version: 1 } });
	});

	it('restores and saves changes that never reached the server', async () => {
		const first = await open();
		first.rename('One');
		await elapse(SAVE_DELAY_MS);
		server.online = false;
		first.rename('Two');
		await elapse(LOCAL_SAVE_DELAY_MS);
		await close(first);
		server.online = true;
		const second = await open();
		expect(readHeading(second.store.committedDocument)).toBe('Two');
		expect(second.sync.unsaved).toBe(true);
		await elapse(SAVE_DELAY_MS);
		expect(readHeading(server.only().document)).toBe('Two');
	});

	it('restores a change when the page unloads before it was stored', async () => {
		const first = await open();
		first.rename('One');
		await elapse(SAVE_DELAY_MS);
		first.rename('Two');
		local.stalled = true;
		first.sync.storeBeforeUnload();
		leases = new FakeLeases();
		local.stalled = false;
		const second = await open();
		expect(readHeading(second.store.committedDocument)).toBe('Two');
		expect(second.sync.unsaved).toBe(true);
	});

	it('writes nothing while unloading when everything is stored', async () => {
		const first = await open();
		const writeBeforeUnload = vi.spyOn(local, 'writeBeforeUnload');
		first.sync.storeBeforeUnload();
		first.rename('One');
		await elapse(LOCAL_SAVE_DELAY_MS);
		first.sync.storeBeforeUnload();
		expect(writeBeforeUnload).not.toHaveBeenCalled();
	});

	it('writes nothing while unloading after another tab took over', async () => {
		const first = await open();
		await open(ARTICLE_TARGET, true);
		const writeBeforeUnload = vi.spyOn(local, 'writeBeforeUnload');
		first.rename('Late');
		first.sync.storeBeforeUnload();
		expect(writeBeforeUnload).not.toHaveBeenCalled();
	});

	it('keeps the base revision of changes restored after the article moved on', async () => {
		const first = await open();
		server.online = false;
		first.rename('Old base');
		await elapse(LOCAL_SAVE_DELAY_MS);
		await close(first);
		server.online = true;
		server.headRevisionId = 'revision-2';
		const revision = { ...ARTICLE.revision, id: 'revision-2' };
		const second = await open({ kind: 'article', article: { ...ARTICLE, revision } });
		expect(second.sync.target).toMatchObject({ baseRevisionId: 'revision-1' });
		expect((await second.sync.publish('')).kind).toBe('outdated');
	});

	it('recognizes a save that finished after the tab was closed', async () => {
		const first = await open();
		first.rename('One');
		await elapse(SAVE_DELAY_MS);
		server.interrupt('save', 'lost-response');
		first.rename('Two');
		await elapse(SAVE_DELAY_MS);
		first.rename('Three');
		await close(first);
		const second = await open();
		expect(second.sync.pause).toBeNull();
		await elapse(SAVE_DELAY_MS);
		expect(readHeading(server.only().document)).toBe('Three');
	});

	it('asks for a decision when the draft changed in the meantime', async () => {
		const first = await open();
		first.rename('One');
		await elapse(SAVE_DELAY_MS);
		server.online = false;
		first.rename('Two');
		await elapse(LOCAL_SAVE_DELAY_MS);
		await close(first);
		server.online = true;
		server.changeElsewhere('draft-1', { ...GRANITE, other: true });
		const second = await open();
		expect(second.sync.pause?.kind).toBe('conflict');
		expect(readHeading(second.store.committedDocument)).toBe('Two');
		await elapse(60_000);
		expect(server.only().document.other).toBe(true);
	});

	it('moves the local copy of a new article to its draft', async () => {
		const first = await open({ kind: 'new', id: 'n1' });
		first.rename('New');
		await elapse(SAVE_DELAY_MS);
		server.online = false;
		first.rename('Newer');
		await elapse(LOCAL_SAVE_DELAY_MS);
		expect(local.find(ADA.id, newArticleKey('n1'))).toMatchObject({
			pending: null,
			movedTo: 'draft-1'
		});
		expect(readPendingHeading(ADA.id, draftKey('draft-1'))).toBe('Newer');
		await close(first);
		server.online = true;
		const second = await open({ kind: 'draft', draftId: 'draft-1' });
		expect(readHeading(second.store.committedDocument)).toBe('Newer');
	});

	it.each(['unsupported_document', 'unsupported_schema_version'])(
		'does not open or save a draft with %s',
		async (code) => {
			const first = await open();
			first.rename('One');
			await elapse(SAVE_DELAY_MS);
			await close(first);
			server.interrupt('load', failWith(409, code));
			expect(await openKind()).toBe('unsupported');
			expect(server.count('save')).toBe(0);
		}
	);

	it('does not open a document with a newer schema', async () => {
		const article = { ...ARTICLE, document: { ...GRANITE, schema: 2 } };
		expect(await openKind({ kind: 'article', article })).toBe('unsupported');
	});

	it('treats a draft of another account as missing', async () => {
		const first = await open({ kind: 'new', id: 'n1' });
		first.rename('Private');
		await elapse(SAVE_DELAY_MS);
		server.account = BEN;
		expect(await openKind({ kind: 'draft', draftId: 'draft-1' })).toBe('missing');
	});
});

describe('languages of articles', () => {
	it('opens a saved draft with its language', async () => {
		const first = await open({ kind: 'new', id: 'n1' });
		first.rename('Basalt');
		first.sync.setLanguage('de');
		await elapse(SAVE_DELAY_MS);
		await close(first);

		const { sync } = await open({ kind: 'draft', draftId: server.only().draft.id });
		expect(sync.target).toEqual({ kind: 'new', slug: null, language: 'de', textKind: 'article' });
	});

	it('opens local changes that were stored before articles had a language', async () => {
		const key = newArticleKey('n1');
		local.records.set(`${ADA.id} ${key}`, {
			accountId: ADA.id,
			key,
			writer: 'earlier',
			updatedAt: 0,
			pending: {
				target: { kind: 'new', slug: 'basalt' } as DraftTarget,
				draft: null,
				title: 'Basalt',
				document: createNewDocument(() => `node-${++ids}`, 'article'),
				redactionGeneration: 0,
				attempt: null
			}
		});
		const { sync } = await open({ kind: 'new', id: 'n1' });
		expect(sync.target).toEqual({
			kind: 'new',
			slug: 'basalt',
			language: 'und',
			textKind: 'article'
		});
		await elapse(SAVE_DELAY_MS);
		expect(sync.status.kind).toBe('saved');
	});

	it('never changes the language of an existing article through a draft', async () => {
		const { sync } = await open();
		sync.setLanguage('de');
		expect(sync.unsaved).toBe(false);
		expect(sync.target).not.toHaveProperty('language');
	});
});

describe('tabs', () => {
	it('lets only one tab edit a draft', async () => {
		await open();
		expect(await openKind()).toBe('elsewhere');
	});

	it('hands over the latest changes and then stops saving', async () => {
		const first = await open();
		first.rename('From the first tab');
		const second = await open(ARTICLE_TARGET, true);
		expect(readHeading(second.store.committedDocument)).toBe('From the first tab');
		expect(first.sync.pause?.kind).toBe('elsewhere');
		first.rename('Too late');
		await elapse(60_000);
		second.rename('From the second tab');
		await elapse(SAVE_DELAY_MS);
		expect(readHeading(server.only().document)).toBe('From the second tab');
	});

	it('leads a tab that takes over a new document during its creation to the draft', async () => {
		const target: StudioTarget = { kind: 'new', id: 'n1' };
		const first = await open(target);
		first.rename('First');
		const taken = await openWith(target, true);
		expect(taken.result).toEqual({ kind: 'moved', draftId: 'draft-1' });
		expect(first.sync.pause?.kind).toBe('elsewhere');
		const second = await open({ kind: 'draft', draftId: 'draft-1' }, true);
		expect(readHeading(second.store.committedDocument)).toBe('First');
		expect(server.drafts.size).toBe(1);
	});

	it('edits a recovered new draft here after another tab opened it', async () => {
		const target: StudioTarget = { kind: 'new', id: 'n1' };
		const first = await open(target);
		server.interrupt('create', 'lost-response');
		first.rename('First');
		await elapse(SAVE_DELAY_MS);
		const second = await open({ kind: 'draft', draftId: 'draft-1' });
		await elapse(RETRY_DELAYS_MS[0]);
		expect(first.sync.pause?.kind).toBe('elsewhere');

		const again = await openWith(target, true);
		expect(again.result).toEqual({ kind: 'moved', draftId: 'draft-1' });
		expect(local.find(ADA.id, newArticleKey('n1'))).toMatchObject({
			pending: null,
			movedTo: 'draft-1'
		});
		const here = await open({ kind: 'draft', draftId: 'draft-1' }, true);
		expect(second.sync.pause?.kind).toBe('elsewhere');
		here.rename('Here');
		await elapse(SAVE_DELAY_MS);
		expect(here.sync.status).toMatchObject({ kind: 'saved', draft: { id: 'draft-1' } });
		expect(server.drafts.size).toBe(1);
	});

	it('does not save a kept version past the tab that holds the draft', async () => {
		const target: StudioTarget = { kind: 'new', id: 'n1' };
		const first = await open(target);
		server.interrupt('create', 'lost-response');
		first.rename('First');
		await elapse(SAVE_DELAY_MS);
		const second = await open({ kind: 'draft', draftId: 'draft-1' });
		second.rename('Second');
		await second.sync.flush();
		await elapse(RETRY_DELAYS_MS[0]);
		expect(first.sync.pause?.kind).toBe('conflict');

		await first.sync.overwriteConflict();
		expect(first.sync.pause?.kind).toBe('elsewhere');
		expect(readHeading(server.only().document)).toBe('Second');

		const here = await open(target, true);
		await elapse(SAVE_DELAY_MS);
		expect(second.sync.pause?.kind).toBe('elsewhere');
		expect(here.sync.status).toMatchObject({ kind: 'saved', draft: { id: 'draft-1' } });
		expect(readHeading(server.only().document)).toBe('First');
		expect(local.find(ADA.id, newArticleKey('n1'))?.movedTo).toBe('draft-1');
	});

	it('does not hold a draft that was created after another tab took over', async () => {
		const target: StudioTarget = { kind: 'new', id: 'n1' };
		const first = await open(target);
		let finishCreate = () => {};
		server.interrupt('create', new Promise<void>((resolve) => (finishCreate = resolve)));
		first.rename('First');
		await elapse(SAVE_DELAY_MS);
		const taking = openWith(target, true);
		await elapse(HANDOVER_WAIT_MS);
		await taking;
		expect(first.sync.pause?.kind).toBe('elsewhere');
		finishCreate();
		await elapse(0);
		expect(server.drafts.size).toBe(1);
		expect(await openKind({ kind: 'draft', draftId: 'draft-1' })).toBe('ready');
	});

	it('takes over another tab only when opening, not when binding later', async () => {
		const first = await open({ kind: 'new', id: 'n1' });
		first.rename('First');
		await elapse(SAVE_DELAY_MS);
		await close(first);
		const here = await open({ kind: 'draft', draftId: 'draft-1' }, true);
		here.rename('Here');
		await elapse(SAVE_DELAY_MS);
		server.publishElsewhere('draft-1');
		const article = { ...ARTICLE, id: 'draft-1-article' };
		const elsewhere = await open({ kind: 'article', article });
		here.rename('Later');
		await elapse(SAVE_DELAY_MS);
		expect(here.sync.pause?.kind).toBe('published');
		await here.sync.saveAsNewDraft();
		expect(here.sync.pause?.kind).toBe('elsewhere');
		expect(elsewhere.sync.pause).toBeNull();
	});

	it('stops when another tab claimed the local copy', async () => {
		const { sync, rename } = await open();
		await local.claim(ADA.id, KEY, 'another-tab');
		rename('One');
		await elapse(LOCAL_SAVE_DELAY_MS);
		expect(sync.pause?.kind).toBe('elsewhere');
		await elapse(60_000);
		expect(server.count('create')).toBe(0);
	});
});

describe('publishing', () => {
	it('saves pending changes first and publishes exactly them', async () => {
		const { sync, rename } = await open();
		rename('Final');
		const outcome = await sync.publish('Rename');
		expect(outcome).toMatchObject({
			kind: 'published',
			publication: { article: { revision: { summary: 'Rename' } } }
		});
		expect(readHeading(server.published[0])).toBe('Final');
		expect(sync.unsaved).toBe(false);
		expect(local.records.size).toBe(0);
	});

	it('publishes a new article under the chosen address', async () => {
		const { sync, rename } = await open({ kind: 'new', id: 'n1' });
		rename('Basalt');
		await elapse(SAVE_DELAY_MS);
		sync.setLanguage('de');
		sync.setSlug('basalt');
		expect(await sync.publish('')).toMatchObject({
			kind: 'published',
			publication: { article: { slug: 'basalt', language: 'de' } }
		});
	});

	it('publishes a new article with the chosen language', async () => {
		const { sync, rename } = await open({ kind: 'new', id: 'n1' });
		rename('Basalt');
		await elapse(SAVE_DELAY_MS);
		expect(server.only().draft.language).toBe('und');
		sync.setLanguage('de');
		sync.setSlug('basalt');
		await elapse(SAVE_DELAY_MS);
		expect(server.only().draft).toMatchObject({ slug: 'basalt', language: 'de' });
		expect((await sync.publish('')).kind).toBe('published');
	});

	it('keeps a new article as a draft until it has a language', async () => {
		const { sync, rename } = await open({ kind: 'new', id: 'n1' });
		rename('Basalt');
		sync.setSlug('basalt');
		expect(await sync.publish('')).toMatchObject({
			kind: 'failed',
			failure: { code: 'language_required' }
		});
		expect(server.published).toHaveLength(0);
		expect(sync.status.kind).toBe('saved');
		expect(server.only().draft).toMatchObject({ slug: 'basalt', language: 'und' });
		sync.setLanguage('de');
		expect((await sync.publish('')).kind).toBe('published');
	});

	it('keeps the language when an address is rejected', async () => {
		const { sync, rename } = await open({ kind: 'new', id: 'n1' });
		rename('Basalt');
		sync.setLanguage('de');
		sync.setSlug('it');
		server.interrupt('create', failWith(400, 'invalid_slug'));
		expect((await sync.publish('')).kind).toBe('failed');
		expect(server.only().draft).toMatchObject({ slug: null, language: 'de' });
	});

	it('reports a rejected address, saves the rest and accepts another address', async () => {
		const { sync, rename } = await open({ kind: 'new', id: 'n1' });
		rename('Basalt');
		await elapse(SAVE_DELAY_MS);
		server.interrupt('save', failWith(400, 'invalid_slug'));
		rename('Basalt rock');
		sync.setSlug('it');
		expect(await sync.publish('')).toMatchObject({
			kind: 'failed',
			failure: { code: 'invalid_slug' }
		});
		expect(server.published).toHaveLength(0);
		expect(sync.status.kind).toBe('saved');
		expect(server.only().draft.slug).toBeNull();
		expect(readHeading(server.only().document)).toBe('Basalt rock');

		sync.setLanguage('de');
		sync.setSlug('basalt');
		expect(await sync.publish('')).toMatchObject({
			kind: 'published',
			publication: { article: { slug: 'basalt' } }
		});
	});

	it('never publishes under an earlier address after an autosave was rejected', async () => {
		const { sync, rename } = await open({ kind: 'new', id: 'n1' });
		rename('Basalt');
		sync.setSlug('basalt');
		await elapse(SAVE_DELAY_MS);
		server.interrupt('save', failWith(400, 'invalid_slug'));
		sync.setSlug('it');
		await elapse(SAVE_DELAY_MS);
		rename('Basalt rock');
		await elapse(SAVE_DELAY_MS);
		expect(sync.status.kind).toBe('saved');
		expect(server.only().draft.slug).toBe('basalt');
		expect(readHeading(server.only().document)).toBe('Basalt rock');
		expect(await sync.publish('')).toMatchObject({
			kind: 'failed',
			failure: { code: 'invalid_slug' }
		});
		expect(server.published).toHaveLength(0);
	});

	describe('licence consent', () => {
		const LICENCE = { key: 'CC-BY-SA-4.0', termsVersion: '2026-12' };

		it('asks for consent before sending and publishes with the confirmed licence', async () => {
			server.licenceConsent = { required: true, licence: LICENCE, reason: 'missing' };
			const { sync, rename } = await open();
			rename('Final');
			expect(await sync.publish('')).toEqual({
				kind: 'licenceRequired',
				state: server.licenceConsent
			});
			expect(server.count('publish')).toBe(0);
			expect(sync.licenceConsent).toEqual(server.licenceConsent);
			expect((await sync.publish('', LICENCE)).kind).toBe('published');
			expect(server.licences).toEqual([LICENCE]);
		});

		it('learns from a rejection that consent is required', async () => {
			const { sync, rename } = await open();
			rename('Final');
			await sync.flush();
			server.licenceConsent = { required: true, licence: LICENCE, reason: 'terms_changed' };
			expect(await sync.publish('')).toMatchObject({
				kind: 'licenceRequired',
				state: { reason: 'terms_changed' }
			});
			expect(server.count('publish')).toBe(1);
			expect(sync.licenceConsent?.required).toBe(true);
		});

		it('repeats an unconfirmed publication with the licence it was sent with', async () => {
			server.licenceConsent = { required: true, licence: LICENCE, reason: 'missing' };
			const { sync, rename } = await open();
			rename('Final');
			server.interrupt('publish', 'lost-response');
			expect((await sync.publish('Rename', LICENCE)).kind).toBe('unconfirmed');
			expect((await sync.publish('Rename')).kind).toBe('published');
			expect(server.licences).toEqual([LICENCE, LICENCE]);
		});

		it('publishes without a licence when consent already exists', async () => {
			server.licenceConsent = { required: false, licence: LICENCE, reason: null };
			const { sync, rename } = await open();
			rename('Final');
			expect((await sync.publish('')).kind).toBe('published');
			expect(server.licences).toEqual([undefined]);
		});

		it('keeps the consent state when the session has expired and publishes after signing in', async () => {
			server.licenceConsent = { required: true, licence: LICENCE, reason: 'missing' };
			const { sync, rename } = await open();
			rename('Final');
			await sync.flush();
			await sync.publish('');
			server.account = null;
			expect((await sync.publish('', LICENCE)).kind).toBe('unsaved');
			expect(sync.status).toEqual({ kind: 'paused', pause: { kind: 'signed-out' } });
			expect(server.published).toHaveLength(0);
			expect(sync.licenceConsent?.required).toBe(true);
			server.account = ADA;
			await sync.resume();
			expect((await sync.publish('', LICENCE)).kind).toBe('published');
		});

		it('reports a draft published elsewhere instead of asking for consent again', async () => {
			server.licenceConsent = { required: true, licence: LICENCE, reason: 'missing' };
			const { sync, rename } = await open();
			rename('Final');
			await sync.flush();
			const draft = server.only().draft;
			await server.publish('csrf-' + ADA.id, draft, {
				kind: 'article',
				summary: '',
				licence: LICENCE
			});
			expect((await sync.publish('Other', LICENCE)).kind).toBe('unsaved');
			expect(sync.status).toMatchObject({ kind: 'paused', pause: { kind: 'published' } });
			expect(server.published).toHaveLength(1);
		});
	});

	it('does not publish incomplete documents', async () => {
		const { sync, rename } = await open();
		server.diagnostics = [{ code: 'invalid_figure', location: 'figure' }];
		rename('One');
		expect((await sync.publish('')).kind).toBe('incomplete');
		expect(server.count('publish')).toBe(0);
		expect(server.drafts.size).toBe(1);
	});

	it('keeps the draft when publishing is rejected', async () => {
		const { sync, rename } = await open();
		server.interrupt('publish', failWith(409, 'media_not_released', { media_id: 'm' }));
		rename('One');
		expect(await sync.publish('')).toMatchObject({
			kind: 'failed',
			failure: { code: 'media_not_released' }
		});
		expect(sync.status.kind).toBe('saved');
		rename('Two');
		await elapse(SAVE_DELAY_MS);
		expect(readHeading(server.only().document)).toBe('Two');
	});

	it('replaces a newer revision only after an explicit decision', async () => {
		const { sync, rename } = await open();
		rename('One');
		server.headRevisionId = 'revision-2';
		expect(await sync.publish('')).toEqual({ kind: 'outdated', headRevisionId: 'revision-2' });
		expect(server.published).toHaveLength(0);
		sync.moveToRevision('revision-2');
		expect((await sync.publish('')).kind).toBe('published');
	});

	it('repeats an unconfirmed publication without publishing twice', async () => {
		const { sync, rename } = await open();
		server.interrupt('publish', 'lost-response');
		rename('One');
		expect((await sync.publish('First')).kind).toBe('unconfirmed');
		expect(sync.unconfirmedSummary).toBe('First');
		expect((await sync.publish('Ignored')).kind).toBe('published');
		expect(server.published).toHaveLength(1);
	});

	it('reports a conflict instead of publishing a version changed elsewhere', async () => {
		const { sync, rename } = await open();
		rename('One');
		await elapse(SAVE_DELAY_MS);
		server.changeElsewhere('draft-1', { ...GRANITE, other: true });
		expect((await sync.publish('')).kind).toBe('unsaved');
		expect(sync.pause?.kind).toBe('conflict');
		expect(server.published).toHaveLength(0);
	});
});

describe('redaction generation', () => {
	const article = (redactionGeneration: number): StudioTarget => ({
		kind: 'article',
		article: { ...ARTICLE, redactionGeneration }
	});

	it('sends the generation of the loaded article with every create and save', async () => {
		server.redactionGeneration = 4;
		const { rename } = await open(article(4));
		rename('One');
		await elapse(SAVE_DELAY_MS);
		rename('Two');
		await elapse(SAVE_DELAY_MS);
		expect(server.sentGenerations).toEqual([4, 4]);
	});

	it('sends the generation that the loaded draft was read with', async () => {
		server.redactionGeneration = 2;
		const first = await open(article(2));
		first.rename('One');
		await elapse(SAVE_DELAY_MS);
		await close(first);
		server.redact();
		const { rename } = await open(article(3));
		rename('Two');
		await elapse(SAVE_DELAY_MS);
		expect(server.sentGenerations).toEqual([2, 2]);
	});

	it('restores a local draft with the generation of the state it is based on', async () => {
		server.redactionGeneration = 5;
		const first = await open(article(2));
		server.online = false;
		first.rename('Offline');
		await elapse(SAVE_DELAY_MS);
		await close(first);
		expect(local.find(ADA.id, KEY)?.pending?.redactionGeneration).toBe(2);
		server.online = true;
		const { sync } = await open(article(5));
		await elapse(SAVE_DELAY_MS);
		expect(sync.pause?.kind).toBe('redacted');
		expect(server.sentGenerations).toEqual([2]);
	});

	it('treats a local draft stored without a generation as the oldest', async () => {
		const stored: Partial<PendingChanges> = {
			target: { kind: 'article', articleId: ARTICLE.id, baseRevisionId: 'revision-1' },
			draft: null,
			title: 'Granite',
			document: GRANITE,
			attempt: null
		};
		local.records.set(`${ADA.id} ${KEY}`, {
			accountId: ADA.id,
			key: KEY,
			writer: 'other',
			updatedAt: 0,
			pending: stored as PendingChanges
		});
		const { sync } = await open(article(9), true);
		await elapse(SAVE_DELAY_MS);
		expect(server.sentGenerations).toEqual([0]);
		expect(sync.unsaved).toBe(false);
	});

	it('takes the new generation when the document is reloaded after a rejection', async () => {
		server.redactionGeneration = 1;
		const onRedacted = vi.fn();
		const stale = await open(article(0), false, { onRedacted });
		stale.rename('One');
		await elapse(SAVE_DELAY_MS);
		expect(stale.sync.pause).toEqual({ kind: 'redacted', final: false });
		expect(onRedacted).toHaveBeenCalledOnce();
		await close(stale);
		const reloaded = await open(article(1), false, { reloaded: true });
		reloaded.rename('Two');
		await elapse(SAVE_DELAY_MS);
		expect(server.sentGenerations).toEqual([0, 1]);
		expect(reloaded.sync.pause).toBeNull();
		expect(readHeading(server.only().document)).toBe('Two');
	});
});

describe('profile pages', () => {
	function publishProfile(revisionId: string, language = 'de') {
		const document = createNewDocument(() => `node-${++ids}`, 'profile');
		server.profile = {
			revisionId,
			publishedAt: '2026-12-18T09:00:00Z',
			language,
			visibility: 'private',
			document,
			redactionGeneration: 0
		};
		return document;
	}

	it('starts with an empty profile document without a language', async () => {
		const { sync, store, rename } = await open(PROFILE_TARGET);
		expect(store.committedDocument.nodes[store.committedDocument.root].type).toBe('profile');
		rename('About me');
		await elapse(SAVE_DELAY_MS);
		expect(server.only().draft).toMatchObject({
			kind: 'profile',
			articleId: null,
			baseRevisionId: null,
			slug: null,
			language: 'und'
		});
		expect(sync.status.kind).toBe('saved');
	});

	it('continues the published page, even while it is private', async () => {
		const document = publishProfile('profile-1');
		const { sync, store } = await open(PROFILE_TARGET);
		expect(store.committedDocument).toEqual(document);
		expect(sync.target).toEqual({ kind: 'profile', baseRevisionId: 'profile-1', language: 'de' });
	});

	it('saves a new language without any other change', async () => {
		publishProfile('profile-1');
		const { sync } = await open(PROFILE_TARGET);
		sync.setLanguage('en');
		await elapse(SAVE_DELAY_MS);
		expect(server.only().draft).toMatchObject({ language: 'en', baseRevisionId: 'profile-1' });
	});

	it('creates no draft when the language was changed back', async () => {
		publishProfile('profile-1');
		const { sync } = await open(PROFILE_TARGET);
		sync.setLanguage('en');
		sync.setLanguage('de');
		await elapse(60_000);
		expect(server.count('create')).toBe(0);
		expect(sync.status.kind).toBe('unchanged');
	});

	it('restores an unsaved language from the browser', async () => {
		publishProfile('profile-1');
		const first = await open(PROFILE_TARGET);
		server.online = false;
		first.sync.setLanguage('en');
		await elapse(LOCAL_SAVE_DELAY_MS);
		await close(first);
		expect(local.find(ADA.id, PROFILE_KEY)?.pending?.target).toMatchObject({ language: 'en' });

		server.online = true;
		const { sync } = await open(PROFILE_TARGET);
		expect(sync.target).toMatchObject({ language: 'en' });
		await elapse(SAVE_DELAY_MS);
		expect(server.only().draft.language).toBe('en');
	});

	it('reopens the same draft instead of creating a second one', async () => {
		const first = await open(PROFILE_TARGET);
		first.rename('One');
		await elapse(SAVE_DELAY_MS);
		await close(first);
		const { store, rename } = await open(PROFILE_TARGET);
		expect(readHeading(store.committedDocument)).toBe('One');
		rename('Two');
		await elapse(SAVE_DELAY_MS);
		expect(readHeading(server.only().document)).toBe('Two');
	});

	it('recognizes its own profile draft when only the response was lost', async () => {
		const { sync, rename } = await open(PROFILE_TARGET);
		server.interrupt('create', 'lost-response');
		rename('One');
		await elapse(SAVE_DELAY_MS + RETRY_DELAYS_MS[0]);
		expect(sync.status.kind).toBe('saved');
		expect(server.drafts.size).toBe(1);
	});

	it('keeps new articles apart from the profile draft', async () => {
		const profile = await open(PROFILE_TARGET);
		profile.rename('About me');
		await elapse(SAVE_DELAY_MS);
		const { sync, rename } = await open({ kind: 'new', id: 'n1' });
		server.interrupt('create', 'lost-request');
		rename('Basalt');
		await elapse(SAVE_DELAY_MS + RETRY_DELAYS_MS[0] + RETRY_DELAYS_MS[1]);
		expect(sync.status.kind).toBe('saved');
		expect(Array.from(server.drafts.values(), ({ draft }) => draft.kind)).toEqual([
			'profile',
			'article'
		]);
	});

	it('publishes with the language and removes the local copy', async () => {
		const { sync, rename } = await open(PROFILE_TARGET);
		rename('About me');
		sync.setLanguage('en');
		expect(await sync.publish('')).toMatchObject({
			kind: 'published',
			publication: { kind: 'profile', profile: { language: 'en', visibility: 'public' } }
		});
		expect(local.records.size).toBe(0);
	});

	it('replaces a page published elsewhere only after a decision', async () => {
		publishProfile('profile-1');
		const { sync, rename } = await open(PROFILE_TARGET);
		rename('Mine');
		publishProfile('profile-2');
		expect(await sync.publish('')).toEqual({ kind: 'outdated', headRevisionId: 'profile-2' });
		sync.moveToRevision('profile-2');
		expect((await sync.publish('')).kind).toBe('published');
		expect(readHeading(server.published[0])).toBe('Mine');
	});

	it('keeps changes when the draft was published elsewhere', async () => {
		const { sync, rename } = await open(PROFILE_TARGET);
		rename('One');
		await elapse(SAVE_DELAY_MS);
		server.publishElsewhere('draft-1');
		rename('Two');
		await elapse(SAVE_DELAY_MS);
		expect(sync.pause?.kind).toBe('published');
		expect(await sync.saveAsNewDraft()).toBe(true);
		expect(await sync.publish('')).toMatchObject({ kind: 'outdated' });
	});

	it('leads links to the draft to the profile page', async () => {
		const opened = await open(PROFILE_TARGET);
		opened.rename('One');
		await elapse(SAVE_DELAY_MS);
		const target: StudioTarget = { kind: 'draft', draftId: 'draft-1' };
		expect(await openKind(target)).toBe('belongs-to-profile');
		server.publishElsewhere('draft-1');
		expect(await openKind(target)).toBe('belongs-to-profile');
	});

	it('asks for an account first', async () => {
		server.account = null;
		expect(await openKind(PROFILE_TARGET)).toBe('signed-out');
		expect(await openKind(ARTICLE_TARGET)).toBe('signed-out');
		expect(await openKind({ kind: 'new', id: 'new-1' })).toBe('signed-out');
	});
});

describe('translations', () => {
	const SOURCE = { articleId: ARTICLE.id, revisionId: ARTICLE.revision.id };
	const TRANSLATION_TARGET: StudioTarget = {
		kind: 'new',
		id: 'n1',
		translation: { original: ARTICLE, language: 'de' }
	};
	const NEW_KEY = newArticleKey('n1');

	function seedTranslation(language: string, document: ArticleDocument) {
		const target: DraftTarget = {
			kind: 'new',
			slug: null,
			language,
			translationSource: SOURCE
		};
		return server.create(`csrf-${ADA.id}`, target, document, 0);
	}

	it('creates no draft until the first change, then exactly one with the whole original', async () => {
		const { sync, store, rename } = await open(TRANSLATION_TARGET);
		await elapse(60_000);
		expect(server.count('create')).toBe(0);
		expect(sync.unsaved).toBe(false);
		expect(sync.status.kind).toBe('unchanged');
		expect(store.committedDocument).toEqual(GRANITE);

		rename('Granit');
		await elapse(SAVE_DELAY_MS);
		expect(server.count('create')).toBe(1);
		const { draft, document } = server.only();
		expect(draft).toMatchObject({ translationSource: SOURCE, language: 'de', articleId: null });
		expect(Object.keys(document.nodes)).toEqual(Object.keys(GRANITE.nodes));
		expect(document.root).toBe(GRANITE.root);
		expect(document.nodes[document.root].layouts).toEqual(GRANITE.nodes[GRANITE.root].layouts);
		expect(readHeading(document)).toBe('Granit');
	});

	it('starts with the text type of the original and saves the chosen one', async () => {
		const original = { ...ARTICLE, textKind: 'essay' } as const;
		const { sync, rename } = await open({
			kind: 'new',
			id: 'n1',
			translation: { original, language: 'de' }
		});
		expect(sync.target).toMatchObject({ kind: 'new', textKind: 'essay' });
		sync.setTextKind('fiction');
		rename('Granit');
		await elapse(SAVE_DELAY_MS);
		expect(server.only().draft).toMatchObject({ textKind: 'fiction' });
	});

	it('uses the article text type for a new article', async () => {
		const { sync, rename } = await open({ kind: 'new', id: 'n2' });
		expect(sync.target).toMatchObject({ kind: 'new', textKind: 'article' });
		rename('Granite');
		await elapse(SAVE_DELAY_MS);
		expect(server.only().draft).toMatchObject({ textKind: 'article' });
	});

	it('never changes the original document', async () => {
		const before = structuredClone(ARTICLE);
		const { rename } = await open(TRANSLATION_TARGET);
		rename('Granit');
		await elapse(SAVE_DELAY_MS);
		expect(ARTICLE).toEqual(before);
		expect(readHeading(ARTICLE.document)).toBe(readHeading(before.document));
	});

	it('adopts the draft that was created when only the response was lost', async () => {
		const { sync, rename } = await open(TRANSLATION_TARGET);
		server.interrupt('create', 'lost-response');
		rename('Granit');
		await elapse(SAVE_DELAY_MS);
		expect(sync.status.kind).toBe('troubled');
		await elapse(RETRY_DELAYS_MS[0]);
		expect(sync.status).toMatchObject({ kind: 'saved', draft: { id: 'draft-1' } });
		expect(server.drafts.size).toBe(1);
		expect(server.count('create')).toBe(1);
	});

	it('does not adopt a translation into another language that has identical content', async () => {
		const { sync, store, rename } = await open(TRANSLATION_TARGET);
		rename('Granit');
		await seedTranslation('fr', store.committedDocument);
		const other = server.find('draft-1');
		server.interrupt('create', 'lost-response');
		await elapse(SAVE_DELAY_MS);
		await elapse(RETRY_DELAYS_MS[0]);
		expect(sync.pause).toBeNull();
		expect(sync.status).toMatchObject({ kind: 'saved', draft: { id: 'draft-2', language: 'de' } });
		expect(server.drafts.size).toBe(2);
		expect(server.find('draft-1')).toEqual(other);
	});

	it('does not adopt a translation into the same language with different content', async () => {
		await seedTranslation('de', GRANITE);
		const { sync, rename } = await open(TRANSLATION_TARGET);
		server.interrupt('create', 'lost-response');
		rename('Granit');
		await elapse(SAVE_DELAY_MS);
		await elapse(RETRY_DELAYS_MS[0]);
		expect(sync.pause).toBeNull();
		expect(sync.status).toMatchObject({ kind: 'saved', draft: { id: 'draft-2' } });
		expect(readHeading(server.find('draft-1').document)).toBe(readHeading(GRANITE));
		expect(readHeading(server.find('draft-2').document)).toBe('Granit');
		expect(server.find('draft-1').draft.version).toBe(1);
	});

	it('does not adopt an earlier draft into the same language with identical content', async () => {
		const { sync, store, rename } = await open(TRANSLATION_TARGET);
		rename('Granit');
		await seedTranslation('de', store.committedDocument);
		const earlier = server.find('draft-1');
		server.interrupt('create', 'lost-response');
		await elapse(SAVE_DELAY_MS);
		await elapse(RETRY_DELAYS_MS[0]);
		expect(sync.pause).toBeNull();
		expect(sync.status).toMatchObject({ kind: 'saved', draft: { id: 'draft-2', language: 'de' } });
		expect(server.drafts.size).toBe(2);
		expect(server.find('draft-1')).toEqual(earlier);
	});

	it('creates nothing while the existing drafts cannot be listed', async () => {
		const { sync, rename } = await open(TRANSLATION_TARGET);
		server.interrupt('list', 'lost-request');
		rename('Granit');
		await elapse(SAVE_DELAY_MS);
		expect(server.count('create')).toBe(0);
		expect(sync.status.kind).toBe('troubled');
		await elapse(RETRY_DELAYS_MS[0]);
		expect(sync.status.kind).toBe('saved');
		expect(server.count('create')).toBe(1);
	});

	it('creates the draft once with its source after a lost request', async () => {
		const { sync, rename } = await open(TRANSLATION_TARGET);
		server.interrupt('create', 'lost-request');
		rename('Granit');
		await elapse(SAVE_DELAY_MS);
		await elapse(RETRY_DELAYS_MS[0]);
		expect(sync.status.kind).toBe('saved');
		expect(server.drafts.size).toBe(1);
		expect(server.only().draft).toMatchObject({ translationSource: SOURCE, language: 'de' });
	});

	it('adopts the created draft after the language was changed while offline', async () => {
		const { sync, rename } = await open(TRANSLATION_TARGET);
		server.interrupt('create', 'lost-response');
		rename('Granit');
		await elapse(SAVE_DELAY_MS);
		expect(sync.status.kind).toBe('troubled');
		server.online = false;
		sync.setLanguage('fr');
		await elapse(RETRY_DELAYS_MS[0]);
		server.online = true;
		sync.retryNow();
		await elapse(SAVE_DELAY_MS);
		await elapse(RETRY_DELAYS_MS[1]);
		expect(server.drafts.size).toBe(1);
		expect(sync.status.kind).toBe('saved');
		expect(server.only().draft).toMatchObject({ language: 'fr', translationSource: SOURCE });
	});

	it('keeps source and language of changes that only reached the browser', async () => {
		const first = await open(TRANSLATION_TARGET);
		server.online = false;
		first.rename('Granit');
		await elapse(SAVE_DELAY_MS);
		await elapse(LOCAL_SAVE_DELAY_MS);
		expect(local.find(ADA.id, NEW_KEY)?.pending?.target).toMatchObject({
			language: 'de',
			translationSource: SOURCE
		});
		await close(first);
		server.online = true;

		const second = await open({ kind: 'new', id: 'n1' });
		expect(readHeading(second.store.committedDocument)).toBe('Granit');
		expect(second.sync.unsaved).toBe(true);
		await elapse(SAVE_DELAY_MS);
		expect(server.only().draft).toMatchObject({ translationSource: SOURCE, language: 'de' });
		expect(readHeading(server.only().document)).toBe('Granit');
	});

	it('keeps the source when a deleted draft is saved as a new one', async () => {
		const { sync, rename } = await open(TRANSLATION_TARGET);
		rename('Granit');
		await elapse(SAVE_DELAY_MS);
		server.drafts.clear();
		rename('Granit 2');
		await elapse(SAVE_DELAY_MS);
		expect(sync.pause?.kind).toBe('missing');
		expect(await sync.saveAsNewDraft()).toBe(true);
		expect(server.only().draft).toMatchObject({ translationSource: SOURCE, language: 'de' });
		expect(readHeading(server.only().document)).toBe('Granit 2');
	});

	it('keeps the draft when the language already exists and publishes after another language was chosen', async () => {
		const { sync, rename } = await open(TRANSLATION_TARGET);
		rename('Granit');
		server.versions.set('de', 'article-9');
		expect(await sync.publish('')).toMatchObject({
			kind: 'failed',
			failure: { code: 'translation_exists', details: { article_id: 'article-9' } }
		});
		expect(server.published).toHaveLength(0);
		expect(server.drafts.size).toBe(1);

		sync.setLanguage('fr');
		expect(await sync.publish('')).toMatchObject({
			kind: 'published',
			publication: { article: { language: 'fr' } }
		});
		expect(server.published).toHaveLength(1);
	});

	it('publishes an unchanged copy through a draft with its source', async () => {
		const { sync } = await open(TRANSLATION_TARGET);
		sync.setSlug('granit');
		expect(sync.unsaved).toBe(false);
		expect(await sync.publish('')).toMatchObject({
			kind: 'published',
			publication: { article: { language: 'de' } }
		});
		expect(server.count('create')).toBe(1);
		expect(server.published).toHaveLength(1);
	});

	it('publishes the same article again after a lost response', async () => {
		const { sync, rename } = await open(TRANSLATION_TARGET);
		server.interrupt('publish', 'lost-response');
		rename('Granit');
		expect((await sync.publish('')).kind).toBe('unconfirmed');
		const outcome = await sync.publish('');
		expect(outcome).toMatchObject({ kind: 'published' });
		expect(server.published).toHaveLength(1);
		expect(outcome.kind === 'published' && outcome.publication).toMatchObject({
			article: { id: server.versions.get('de'), language: 'de' }
		});
	});
});
