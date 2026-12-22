// SPDX-License-Identifier: AGPL-3.0-only

const CODE_PARAMETER = 'code';

export function readInvitationFragment(hash: string): string | undefined {
	const code = new URLSearchParams(hash.replace(/^#/, '')).get(CODE_PARAMETER)?.trim();
	return code ? code : undefined;
}
