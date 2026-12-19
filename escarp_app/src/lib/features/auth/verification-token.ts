// SPDX-License-Identifier: AGPL-3.0-only

const TOKEN_PARAMETER = 'token';
const TOKEN_SHAPE = /^[0-9a-f]{64}$/;

export type VerificationTokenReading =
	{ kind: 'found'; token: string } | { kind: 'malformed' } | { kind: 'missing' };

export function readVerificationToken(fragment: string): VerificationTokenReading {
	const parameters = new URLSearchParams(fragment.replace(/^#/, ''));
	const token = parameters.get(TOKEN_PARAMETER);
	if (token === null || token.length === 0) return { kind: 'missing' };
	return TOKEN_SHAPE.test(token) ? { kind: 'found', token } : { kind: 'malformed' };
}

export function containsVerificationToken(fragment: string): boolean {
	return readVerificationToken(fragment).kind !== 'missing';
}
