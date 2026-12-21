// SPDX-License-Identifier: AGPL-3.0-only

import { m } from '#lib/paraglide/messages.js';

export const TEXT_KINDS = ['article', 'essay', 'curatorial', 'interpretation', 'fiction'] as const;

export type TextKind = (typeof TEXT_KINDS)[number];

export const DEFAULT_TEXT_KIND: TextKind = 'article';

export function readTextKind(value: unknown): TextKind | undefined {
	return TEXT_KINDS.find((kind) => kind === value);
}

const DESCRIPTIONS: Record<TextKind, () => string> = {
	article: () => m.text_kind_article(),
	essay: () => m.text_kind_essay(),
	curatorial: () => m.text_kind_curatorial(),
	interpretation: () => m.text_kind_interpretation(),
	fiction: () => m.text_kind_fiction()
};

export function describeTextKind(kind: TextKind): string {
	return DESCRIPTIONS[kind]();
}

export function listTextKindOptions(): { value: TextKind; label: string }[] {
	return TEXT_KINDS.map((value) => ({ value, label: describeTextKind(value) }));
}
