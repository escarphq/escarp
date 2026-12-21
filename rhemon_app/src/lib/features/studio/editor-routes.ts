// SPDX-License-Identifier: AGPL-3.0-only

import { resolve } from '$app/paths';

export interface EditorRoutes {
	home: () => string;
	article: (articleId: string) => string;
	draft: (draftId: string) => string;
	newDraft: (id: string) => string;
	profile: () => string;
}

export const STUDIO_ROUTES: EditorRoutes = {
	home: () => resolve('/studio'),
	article: (articleId) => resolve('/studio/[article]', { article: articleId }),
	draft: (draftId) => resolve('/studio/drafts/[draft]', { draft: draftId }),
	newDraft: (id) => `${resolve('/studio/drafts/new')}?id=${id}`,
	profile: () => resolve('/studio/drafts/profile')
};

export const EDIT_ROUTES: EditorRoutes = {
	home: () => resolve('/edit'),
	article: (articleId) => resolve('/edit/[article]', { article: articleId }),
	draft: (draftId) => resolve('/edit/drafts/[draft]', { draft: draftId }),
	newDraft: (id) => `${resolve('/edit/drafts/new')}?id=${id}`,
	profile: STUDIO_ROUTES.profile
};
