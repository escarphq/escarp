// SPDX-License-Identifier: AGPL-3.0-only

import type { ApiFetch } from '#lib/api/client.ts';
import type { VersionSelection } from '#lib/features/articles/address.ts';
import {
	isUuid,
	loadArticleRevision,
	type RevisionInfo,
	type RevisionPage
} from '#lib/features/articles/api.ts';

export type VersionSide = 'from' | 'to';

export type SelectedVersions = Partial<Record<VersionSide, RevisionInfo>>;

export function canBeSelected(
	side: VersionSide,
	revision: RevisionInfo,
	headRevisionId: string
): boolean {
	return side === 'from' ? revision.id !== headRevisionId : revision.parentId !== null;
}

export async function loadSelectedVersions(
	fetch: ApiFetch,
	article: string,
	parameters: URLSearchParams,
	{ revisions, headRevisionId }: RevisionPage
): Promise<SelectedVersions> {
	async function load(side: VersionSide): Promise<RevisionInfo | undefined> {
		const id = parameters.get(side);
		if (id === null || !isUuid(id)) return undefined;
		const revision = revisions.find((entry) => entry.id === id) ?? (await loadRevision(id));
		return revision && canBeSelected(side, revision, headRevisionId) ? revision : undefined;
	}

	async function loadRevision(id: string): Promise<RevisionInfo | undefined> {
		const loaded = await loadArticleRevision(fetch, article, id);
		return loaded.ok ? loaded.value.revision : undefined;
	}

	const [from, to] = await Promise.all([load('from'), load('to')]);
	return { ...(from && { from }), ...(to && { to }) };
}

export function chooseVersions(
	{ revisions, headRevisionId }: RevisionPage,
	selected: SelectedVersions
): VersionSelection {
	const to =
		selected.to ??
		revisions.find(
			(revision) =>
				canBeSelected('to', revision, headRevisionId) && revision.id !== selected.from?.id
		);
	const older = revisions.slice(revisions.findIndex(({ id }) => id === to?.id) + 1);
	const from =
		selected.from ?? older.find((revision) => canBeSelected('from', revision, headRevisionId));
	return { from: from?.id, to: to?.id };
}

export function listOtherPageVersions(
	{ revisions }: RevisionPage,
	selected: SelectedVersions
): RevisionInfo[] {
	const versions = [selected.to, selected.from].filter(
		(revision): revision is RevisionInfo => revision !== undefined
	);
	return versions.filter(({ id }) => !revisions.some((revision) => revision.id === id));
}
