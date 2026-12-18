// SPDX-License-Identifier: AGPL-3.0-only

import { defineEnvVars } from '@sveltejs/kit/env';

const DEFAULT_API_URL = 'http://localhost:8080';

function parseApiOrigin(value: string | undefined): string {
	const url = new URL(value ?? DEFAULT_API_URL);
	if (url.protocol !== 'http:' && url.protocol !== 'https:') {
		throw new Error('ESCARP_API_URL must be an http or https URL.');
	}
	return url.origin;
}

export const variables = defineEnvVars({
	ESCARP_API_URL: {
		schema: parseApiOrigin,
		description: 'Address at which the server-side renderer reaches the Escarp API.'
	}
});
