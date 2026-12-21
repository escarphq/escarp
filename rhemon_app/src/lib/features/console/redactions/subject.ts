// SPDX-License-Identifier: AGPL-3.0-only

import type { ProfileDocumentLoad, PublicProfile } from '#lib/features/profiles/api.ts';
import type { ArticleHistory } from './article-history.ts';
import { ArticleSelection, ProfileSelection } from './selection.svelte.ts';

export interface ArticleSubject {
	kind: 'article';
	history: ArticleHistory;
	selection: ArticleSelection;
}

export interface ProfileSubject {
	kind: 'profile';
	profile: PublicProfile;
	document: ProfileDocumentLoad;
	selection: ProfileSelection;
}

export type RedactionSubject = ArticleSubject | ProfileSubject;

const PROFILE_PATH = /\/@([^/?#]+)/;

export function readUsernameInput(input: string): string {
	const trimmed = input.trim();
	const username = PROFILE_PATH.exec(trimmed)?.[1] ?? trimmed.replace(/^@/, '');
	return username.toLowerCase();
}

export function createArticleSubject(history: ArticleHistory): ArticleSubject {
	return { kind: 'article', history, selection: new ArticleSelection() };
}

export function createProfileSubject(
	profile: PublicProfile,
	document: ProfileDocumentLoad
): ProfileSubject {
	return { kind: 'profile', profile, document, selection: new ProfileSelection() };
}
