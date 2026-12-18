// SPDX-License-Identifier: AGPL-3.0-only

import CircleDot from '@lucide/svelte/icons/circle-dot';
import FlaskConical from '@lucide/svelte/icons/flask-conical';
import type { StudioIcon } from '../ui/icon.ts';
import { SAVE_REASON } from './studio-commands.ts';

export type DocumentStatusTone = 'neutral' | 'attention';

export interface DocumentStatus {
	label: string;
	detail: string;
	icon: StudioIcon;
	tone: DocumentStatusTone;
}

const DEMO_STATUS: DocumentStatus = {
	label: 'Demo',
	detail: `Sample document. ${SAVE_REASON}`,
	icon: FlaskConical,
	tone: 'neutral'
};

const UNSAVED_STATUS: DocumentStatus = {
	label: 'Unsaved changes',
	detail: SAVE_REASON,
	icon: CircleDot,
	tone: 'attention'
};

export function describeDocumentStatus(dirty: boolean): DocumentStatus {
	return dirty ? UNSAVED_STATUS : DEMO_STATUS;
}
