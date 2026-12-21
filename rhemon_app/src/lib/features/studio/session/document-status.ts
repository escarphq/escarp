// SPDX-License-Identifier: AGPL-3.0-only

import { m } from '#lib/paraglide/messages.js';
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

function describeBackup(canBackUp: boolean): string {
	return canBackUp ? m.studio_status_backed_up() : m.studio_status_not_backed_up();
}

function describeTrouble(trouble: SyncTrouble, canBackUp: boolean): DocumentStatus {
	const backup = describeBackup(canBackUp);
	if (trouble.failure.kind === 'unreachable') {
		return {
			label: m.studio_status_offline_label(),
			detail: m.studio_status_offline_detail({ backup }),
			icon: CloudOff,
			tone: 'attention'
		};
	}
	const next = trouble.retrying ? m.studio_status_retrying() : m.studio_status_retry_after_change();
	return {
		label: m.studio_status_not_saved_label(),
		detail: `${describeFailure(trouble.failure)} ${backup} ${next}`,
		icon: TriangleAlert,
		tone: 'attention'
	};
}

function describePublished(revision: RevisionInfo | undefined): DocumentStatus {
	if (!revision) {
		return {
			label: m.studio_status_new_article_label(),
			detail: m.studio_status_nothing_saved(),
			icon: FilePen,
			tone: 'neutral'
		};
	}
	const date = formatRevisionTimestamp(revision.createdAt);
	return {
		label: m.studio_status_published_label(),
		detail: revision.author
			? m.studio_status_published_detail_author({ date, author: revision.author.username })
			: m.studio_status_published_detail({ date }),
		icon: Globe,
		tone: 'neutral'
	};
}

function describeProfile(published: OwnProfileDocument | null): DocumentStatus {
	if (!published) {
		return {
			label: m.studio_status_new_profile_label(),
			detail: m.studio_status_nothing_saved(),
			icon: FilePen,
			tone: 'neutral'
		};
	}
	const date = formatRevisionTimestamp(published.publishedAt);
	return published.visibility === 'public'
		? {
				label: m.studio_status_published_label(),
				detail: m.studio_status_profile_published_detail({ date }),
				icon: Globe,
				tone: 'neutral'
			}
		: {
				label: m.studio_status_private_label(),
				detail: m.studio_status_private_detail({ date }),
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
				label: m.studio_status_unsaved_label(),
				detail: m.studio_status_unsaved_detail({ backup: describeBackup(canBackUp) }),
				icon: CircleDot,
				tone: 'attention'
			};
		case 'saving':
			return {
				label: m.studio_status_saving_label(),
				detail: m.studio_status_saving_detail(),
				icon: CloudUpload,
				tone: 'neutral'
			};
		case 'saved':
			return {
				label: m.studio_status_saved_label(),
				detail: m.studio_status_saved_detail({
					date: formatRevisionTimestamp(status.draft.updatedAt)
				}),
				icon: Cloud,
				tone: 'neutral'
			};
		case 'troubled':
			return describeTrouble(status.trouble, canBackUp);
		case 'paused': {
			const { label, detail } = describePause(status.pause);
			const { pause } = status;
			const silent = pause.kind === 'elsewhere' || pause.kind === 'redacted';
			const backup = silent ? '' : ` ${describeBackup(canBackUp)}`;
			return { label, detail: `${detail}${backup}`, icon: TriangleAlert, tone: 'attention' };
		}
	}
}
