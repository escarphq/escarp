// SPDX-License-Identifier: AGPL-3.0-only

import CircleDot from '@lucide/svelte/icons/circle-dot';
import Globe from '@lucide/svelte/icons/globe';
import type { RevisionInfo } from '#lib/features/articles/api.ts';
import { formatRevisionTimestamp } from '#lib/features/articles/format.ts';
import type { StudioIcon } from '../ui/icon.ts';
import { SAVE_REASON } from './studio-commands.ts';

export type DocumentStatusTone = 'neutral' | 'attention';

export interface DocumentStatus {
	label: string;
	detail: string;
	icon: StudioIcon;
	tone: DocumentStatusTone;
}

export function describeDocumentStatus(dirty: boolean, revision: RevisionInfo): DocumentStatus {
	if (dirty) {
		return {
			label: 'Unsaved changes',
			detail: `Not saved and not published. ${SAVE_REASON}`,
			icon: CircleDot,
			tone: 'attention'
		};
	}
	return {
		label: 'Published',
		detail: `Published revision of ${formatRevisionTimestamp(revision.createdAt)}${revision.author ? ` by ${revision.author.username}` : ''}.`,
		icon: Globe,
		tone: 'neutral'
	};
}
