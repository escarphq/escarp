// SPDX-License-Identifier: AGPL-3.0-only

import type { Component, Snippet } from 'svelte';
import { m } from '#lib/paraglide/messages.js';
import { generateUuidV7 } from '#lib/features/documents/ids.ts';
import { createNewDocument } from './drafts/new-document.ts';
import type { OpenServices } from './drafts/open-document.ts';
import { STUDIO_ROUTES, type EditorRoutes } from './editor-routes.ts';
import StudioPage from './shell/StudioPage.svelte';
import StudioShell from './shell/StudioShell.svelte';

export interface EditorTexts {
	signInTitle: () => string;
	signInText: () => string;
	unsupportedText: () => string;
	leaveDiscarding: () => string;
	leaveKeeping: () => string;
	leaveUploading: () => string;
}

export interface EditorHost {
	Shell: Component;
	Page: Component<{ children: Snippet }>;
	routes: EditorRoutes;
	texts: EditorTexts;
	createDocument: OpenServices['createDocument'];
}

export const STUDIO_HOST: EditorHost = {
	Shell: StudioShell,
	Page: StudioPage,
	routes: STUDIO_ROUTES,
	texts: {
		signInTitle: m.studio_loader_sign_in_title,
		signInText: m.studio_loader_sign_in_text,
		unsupportedText: m.studio_loader_unsupported_text,
		leaveDiscarding: m.studio_leave_discard,
		leaveKeeping: m.studio_leave_kept,
		leaveUploading: m.studio_leave_uploads
	},
	createDocument: (type) => createNewDocument(generateUuidV7, type)
};
