// SPDX-License-Identifier: AGPL-3.0-only

export type IdentityKind = 'user' | 'bot';

export function readIdentityKind(value: unknown): IdentityKind {
	return value === 'bot' ? 'bot' : 'user';
}
