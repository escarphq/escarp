// SPDX-License-Identifier: AGPL-3.0-only

import type { AssetId } from '#lib/features/documents/types.ts';
import type { MediaVariant } from '#lib/features/media/api.ts';
import type { OwnProfile, ProfileChanges } from './api.ts';

export interface DraftAvatar {
	mediaId: AssetId;
	variants: readonly MediaVariant[];
	publishedUnder: string | null;
}

export interface ProfileDraft {
	displayName: string;
	biography: string;
	avatar: DraftAvatar | null;
}

export type ProfileField = keyof ProfileDraft;

const PROFILE_FIELDS: readonly ProfileField[] = ['displayName', 'biography', 'avatar'];

export function createProfileDraft(profile: OwnProfile): ProfileDraft {
	const { displayName, biography, avatar } = profile;
	return {
		displayName,
		biography,
		avatar: avatar && {
			mediaId: avatar.mediaId,
			variants: avatar.variants,
			publishedUnder: null
		}
	};
}

export function listChangedFields(base: ProfileDraft, draft: ProfileDraft): ProfileField[] {
	return PROFILE_FIELDS.filter(
		(field) => readComparable(base, field) !== readComparable(draft, field)
	);
}

export function createProfileChanges(base: ProfileDraft, draft: ProfileDraft): ProfileChanges {
	const changed = listChangedFields(base, draft);
	return {
		displayName: changed.includes('displayName') ? draft.displayName : undefined,
		biography: changed.includes('biography') ? draft.biography : undefined,
		avatarMediaId: changed.includes('avatar') ? (draft.avatar?.mediaId ?? null) : undefined
	};
}

export function rebaseProfileDraft(
	draft: ProfileDraft,
	base: ProfileDraft,
	latest: ProfileDraft
): ProfileDraft {
	const edited = listChangedFields(base, draft);
	return {
		displayName: edited.includes('displayName') ? draft.displayName : latest.displayName,
		biography: edited.includes('biography') ? draft.biography : latest.biography,
		avatar: edited.includes('avatar') ? draft.avatar : latest.avatar
	};
}

export function listConflictingFields(
	draft: ProfileDraft,
	base: ProfileDraft,
	latest: ProfileDraft
): ProfileField[] {
	const changedElsewhere = listChangedFields(base, latest);
	const stillDifferent = listChangedFields(latest, draft);
	return listChangedFields(base, draft).filter(
		(field) => changedElsewhere.includes(field) && stillDifferent.includes(field)
	);
}

function readComparable(draft: ProfileDraft, field: ProfileField): string | null {
	return field === 'avatar' ? (draft.avatar?.mediaId ?? null) : draft[field].trim();
}
