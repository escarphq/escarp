// SPDX-License-Identifier: AGPL-3.0-only

import { goto } from '$app/navigation';
import type { EditorRoutes } from '../editor-routes.ts';
import type { StudioSession } from '../session/studio-session.svelte.ts';

export function resolveDocumentPath(session: StudioSession, routes: EditorRoutes): string {
	const { articleId, profile, sync } = session;
	if (profile) return routes.profile();
	if (articleId !== undefined) return routes.article(articleId);
	if (sync.draft) return routes.draft(sync.draft.id);
	const [newDraftPath] = routes.newDraft('').split('?');
	return `${newDraftPath}${location.search}`;
}

export async function switchEditor(session: StudioSession, routes: EditorRoutes) {
	session.finishTextEdit();
	await session.sync.flush();
	// eslint-disable-next-line svelte/no-navigation-without-resolve
	await goto(resolveDocumentPath(session, routes));
}
