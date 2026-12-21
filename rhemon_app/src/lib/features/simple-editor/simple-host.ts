// SPDX-License-Identifier: AGPL-3.0-only

import { generateUuidV7 } from '#lib/features/documents/ids.ts';
import type { EditorHost } from '#lib/features/studio/editor-host.ts';
import { EDIT_ROUTES } from '#lib/features/studio/editor-routes.ts';
import { m } from '#lib/paraglide/messages.js';
import { createFlowDocument } from './new-document.ts';
import SimplePage from './SimplePage.svelte';
import SimpleShell from './SimpleShell.svelte';

export const SIMPLE_HOST: EditorHost = {
	Shell: SimpleShell,
	Page: SimplePage,
	routes: EDIT_ROUTES,
	texts: {
		signInTitle: m.simple_sign_in_title,
		signInText: m.simple_sign_in_text,
		unsupportedText: m.simple_unsupported_text,
		leaveDiscarding: m.simple_leave_discard,
		leaveKeeping: m.simple_leave_kept,
		leaveUploading: m.simple_leave_uploads
	},
	createDocument: () => createFlowDocument(generateUuidV7)
};
