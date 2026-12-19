// SPDX-License-Identifier: AGPL-3.0-only

import { m } from '#lib/paraglide/messages.js';

export type RequiredAttribution = 'creator' | 'sourceUrl';

export interface MediaLicense {
	key: string;
	label: string;
	requires?: RequiredAttribution;
}

export const MEDIA_LICENSES: readonly MediaLicense[] = [
	{ key: 'CC-BY-SA-4.0', label: 'CC BY-SA 4.0', requires: 'creator' },
	{ key: 'CC-BY-4.0', label: 'CC BY 4.0', requires: 'creator' },
	{ key: 'CC0-1.0', label: 'CC0 1.0' },
	{
		key: 'public-domain',
		get label() {
			return m.media_license_public_domain();
		},
		requires: 'sourceUrl'
	}
];

export function findLicense(key: string | null): MediaLicense | undefined {
	return MEDIA_LICENSES.find((license) => license.key === key);
}

export function describeLicense(key: string): string {
	return findLicense(key)?.label ?? key;
}
