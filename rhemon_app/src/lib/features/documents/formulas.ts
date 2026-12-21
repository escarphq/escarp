// SPDX-License-Identifier: AGPL-3.0-only

import { MAX_ALT_LENGTH, MAX_INLINE_FORMULA_LENGTH } from './limits.ts';
import { collapseControlCharacters, isLongerThan } from './plain-text.ts';
import type { MathInline } from './types.ts';

const CONTROL_CHARACTER = /\p{Cc}/u;

function isDescription(alt: unknown): boolean {
	return typeof alt === 'string' && !isLongerThan(alt, MAX_ALT_LENGTH);
}

export function isMathInline(inline: object): inline is MathInline {
	const { type, tex, alt } = inline as Record<string, unknown>;
	return (
		type === 'math' &&
		typeof tex === 'string' &&
		tex.trim() !== '' &&
		!isLongerThan(tex, MAX_INLINE_FORMULA_LENGTH) &&
		!CONTROL_CHARACTER.test(tex) &&
		(alt === undefined || isDescription(alt))
	);
}

export function withoutUnknownMathFields({ tex, alt }: MathInline): MathInline {
	const description = collapseControlCharacters(alt ?? '').trim();
	return description === '' ? { type: 'math', tex } : { type: 'math', tex, alt: description };
}
