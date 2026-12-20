// SPDX-License-Identifier: AGPL-3.0-only

import type { DraftMetadata } from '#lib/features/drafts/api.ts';
import {
	articleKey,
	draftKey,
	PROFILE_KEY,
	readNewArticleKey,
	type LocalDraft
} from './local-drafts.ts';

export type DraftLocation =
	| { kind: 'article'; articleId: string }
	| { kind: 'draft'; draftId: string }
	| { kind: 'new'; id: string }
	| { kind: 'profile' };

export interface DraftEntry {
	key: string;
	title: string;
	location: DraftLocation;
	updatedAt: string;
	unsaved: boolean;
}

function describeServerDraft(draft: DraftMetadata): DraftEntry {
	const { id, kind, articleId, title, updatedAt } = draft;
	const shared = { title, updatedAt, unsaved: false };
	if (kind === 'profile') return { ...shared, key: PROFILE_KEY, location: { kind } };
	return articleId === null
		? { ...shared, key: draftKey(id), location: { kind: 'draft', draftId: id } }
		: { ...shared, key: articleKey(articleId), location: { kind: 'article', articleId } };
}

function describeLocalDraft(local: LocalDraft): DraftEntry[] {
	const { key, pending } = local;
	if (!pending) return [];
	const { target, draft, title } = pending;
	const newId = readNewArticleKey(key);
	const shared = { key, title, updatedAt: new Date(local.updatedAt).toISOString(), unsaved: true };
	if (target.kind === 'article') {
		return [{ ...shared, location: { kind: 'article', articleId: target.articleId } }];
	}
	if (target.kind === 'profile') return [{ ...shared, location: { kind: 'profile' } }];
	if (newId !== undefined) return [{ ...shared, location: { kind: 'new', id: newId } }];
	return draft ? [{ ...shared, location: { kind: 'draft', draftId: draft.id } }] : [];
}

export function mergeDraftEntries(
	server: readonly DraftMetadata[],
	local: readonly LocalDraft[]
): DraftEntry[] {
	const unsavedTitles = new Map(
		local.flatMap(({ key, pending }) => (pending ? [[key, pending.title] as const] : []))
	);
	const entries = server.map((draft) => {
		const entry = describeServerDraft(draft);
		const unsavedTitle = unsavedTitles.get(entry.key);
		return unsavedTitle === undefined ? entry : { ...entry, title: unsavedTitle, unsaved: true };
	});
	const listed = new Set(entries.map((entry) => entry.key));
	const onlyLocal = local.flatMap(describeLocalDraft).filter((entry) => !listed.has(entry.key));
	return [...entries, ...onlyLocal].sort((a, b) => b.updatedAt.localeCompare(a.updatedAt));
}
