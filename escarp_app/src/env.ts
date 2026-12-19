// SPDX-License-Identifier: AGPL-3.0-only

import { defineEnvVars } from '@sveltejs/kit/env';

const DEFAULT_API_URL = 'http://localhost:8080';

function parseApiOrigin(value: string | undefined): string {
	const url = new URL(value ?? DEFAULT_API_URL);
	if (url.protocol !== 'http:' && url.protocol !== 'https:') {
		throw new Error('RHEMON_API_URL must be an http or https URL.');
	}
	return url.origin;
}

function rejectRenamedVariable(value: string | undefined): void {
	if (value !== undefined) {
		throw new Error('ESCARP_API_URL is now called RHEMON_API_URL. Rename the variable.');
	}
}

export const variables = defineEnvVars({
	RHEMON_API_URL: {
		schema: parseApiOrigin,
		description: 'Address at which the server-side renderer reaches the Rhemon API.'
	},
	ESCARP_API_URL: {
		schema: rejectRenamedVariable,
		description: 'Former name of RHEMON_API_URL. The application does not start while it is set.'
	}
});
