// SPDX-License-Identifier: AGPL-3.0-only

import { m } from '#lib/paraglide/messages.js';

export const CHANGE_KINDS = [
	'created',
	'edited',
	'restored',
	'reverted',
	'translated',
	'language_changed',
	'address_changed',
	'text_kind_changed',
	'translation_linked',
	'translation_unlinked'
] as const;

export type ChangeKind = (typeof CHANGE_KINDS)[number];

export function readChangeKind(value: unknown): ChangeKind | undefined {
	return CHANGE_KINDS.find((kind) => kind === value);
}

const DESCRIPTIONS: Record<ChangeKind, () => string> = {
	created: () => m.changes_kind_created(),
	edited: () => m.changes_kind_edited(),
	restored: () => m.changes_kind_restored(),
	reverted: () => m.changes_kind_reverted(),
	translated: () => m.changes_kind_translated(),
	language_changed: () => m.changes_kind_language_changed(),
	address_changed: () => m.changes_kind_address_changed(),
	text_kind_changed: () => m.changes_kind_text_kind_changed(),
	translation_linked: () => m.changes_kind_translation_linked(),
	translation_unlinked: () => m.changes_kind_translation_unlinked()
};

export function describeChangeKind(kind: string): string {
	const known = readChangeKind(kind);
	return known === undefined ? m.changes_kind_unknown() : DESCRIPTIONS[known]();
}

export function listChangeKindOptions(): { value: ChangeKind; label: string }[] {
	return CHANGE_KINDS.map((value) => ({ value, label: describeChangeKind(value) }));
}
