// SPDX-License-Identifier: AGPL-3.0-only

import TriangleAlert from '@lucide/svelte/icons/triangle-alert';
import CircleDot from '@lucide/svelte/icons/circle-dot';
import Cloud from '@lucide/svelte/icons/cloud';
import CloudOff from '@lucide/svelte/icons/cloud-off';
import CloudUpload from '@lucide/svelte/icons/cloud-upload';
import FilePen from '@lucide/svelte/icons/file-pen';
import Globe from '@lucide/svelte/icons/globe';
import Lock from '@lucide/svelte/icons/lock';
import type { RevisionInfo } from '#lib/features/articles/api.ts';
import type { OwnProfileDocument } from '#lib/features/profiles/own-document.ts';
import { formatRevisionTimestamp } from '#lib/features/articles/format.ts';
import type { SyncStatus, SyncTrouble } from '../drafts/draft-sync.svelte.ts';
import { describeFailure, describePause } from '../drafts/messages.ts';
import type { StudioIcon } from '../ui/icon.ts';

export type DocumentStatusTone = 'neutral' | 'attention';

export interface DocumentStatus {
	label: string;
	detail: string;
	icon: StudioIcon;
	tone: DocumentStatusTone;
}

export interface DocumentStatusContext {
	status: SyncStatus;
	revision: RevisionInfo | undefined;
	profile: { published: OwnProfileDocument | null } | null;
	canBackUp: boolean;
}

const BACKED_UP = 'Your changes are kept in this browser.';
const NOT_BACKED_UP =
	'This browser cannot store your changes. They are lost if you close this tab.';

function describeBackup(canBackUp: boolean): string {
	return canBackUp ? BACKED_UP : NOT_BACKED_UP;
}

function describeTrouble(trouble: SyncTrouble, canBackUp: boolean): DocumentStatus {
	const backup = describeBackup(canBackUp);
	if (trouble.failure.kind === 'unreachable') {
		return {
			label: 'Offline',
			detail: `Rhemon could not be reached. ${backup} Saving is tried again automatically.`,
			icon: CloudOff,
			tone: 'attention'
		};
	}
	const next = trouble.retrying
		? 'Saving is tried again automatically.'
		: 'Saving is tried again after your next change.';
	return {
		label: 'Not saved',
		detail: `${describeFailure(trouble.failure)} ${backup} ${next}`,
		icon: TriangleAlert,
		tone: 'attention'
	};
}

function describePublished(revision: RevisionInfo | undefined): DocumentStatus {
	if (!revision) {
		return {
			label: 'New article',
			detail: 'Nothing is saved until you make a change.',
			icon: FilePen,
			tone: 'neutral'
		};
	}
	const author = revision.author ? ` by ${revision.author.username}` : '';
	return {
		label: 'Published',
		detail: `Published revision of ${formatRevisionTimestamp(revision.createdAt)}${author}.`,
		icon: Globe,
		tone: 'neutral'
	};
}

function describeProfile(published: OwnProfileDocument | null): DocumentStatus {
	if (!published) {
		return {
			label: 'New profile page',
			detail: 'Nothing is saved until you make a change.',
			icon: FilePen,
			tone: 'neutral'
		};
	}
	const date = formatRevisionTimestamp(published.publishedAt);
	return published.visibility === 'public'
		? { label: 'Published', detail: `Published ${date}.`, icon: Globe, tone: 'neutral' }
		: {
				label: 'Private',
				detail: `Published ${date} and made private since. Only you can see this page.`,
				icon: Lock,
				tone: 'neutral'
			};
}

export function describeDocumentStatus(context: DocumentStatusContext): DocumentStatus {
	const { status, revision, profile, canBackUp } = context;
	switch (status.kind) {
		case 'unchanged':
			return profile ? describeProfile(profile.published) : describePublished(revision);
		case 'pending':
			return {
				label: 'Unsaved changes',
				detail: `Not saved to Rhemon yet. ${describeBackup(canBackUp)}`,
				icon: CircleDot,
				tone: 'attention'
			};
		case 'saving':
			return {
				label: 'Saving…',
				detail: 'Your changes are being sent to Rhemon.',
				icon: CloudUpload,
				tone: 'neutral'
			};
		case 'saved':
			return {
				label: 'Draft saved',
				detail: `Saved ${formatRevisionTimestamp(status.draft.updatedAt)}. Only you can see this draft until you publish it.`,
				icon: Cloud,
				tone: 'neutral'
			};
		case 'troubled':
			return describeTrouble(status.trouble, canBackUp);
		case 'paused': {
			const { label, detail } = describePause(status.pause);
			const backup = status.pause.kind === 'elsewhere' ? '' : ` ${describeBackup(canBackUp)}`;
			return { label, detail: `${detail}${backup}`, icon: TriangleAlert, tone: 'attention' };
		}
	}
}
