// SPDX-License-Identifier: AGPL-3.0-only

import { defineEnvVars } from '@sveltejs/kit/env';

const DEFAULT_API_URL = 'http://localhost:8080';

function isWebUrl(url: URL): boolean {
	return url.protocol === 'http:' || url.protocol === 'https:';
}

function parseApiOrigin(value: string | undefined): string {
	const url = new URL(value ?? DEFAULT_API_URL);
	if (!isWebUrl(url)) throw new Error('RHEMON_API_URL must be an http or https URL.');
	return url.origin;
}

function createPageUrlParser(name: string): (value: string | undefined) => string | undefined {
	return (value) => {
		const address = value?.trim();
		if (!address) return undefined;
		const url = URL.parse(address);
		if (!url || !isWebUrl(url) || url.username || url.password) {
			throw new Error(`${name} must be a complete http or https URL without credentials.`);
		}
		return url.href;
	};
}

function parseStudioSwitch(value: string | undefined): boolean {
	if (value === undefined || value === '' || value === 'false') return false;
	if (value === 'true') return true;
	throw new Error('RHEMON_STUDIO_ENABLED must be true or false.');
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
	RHEMON_TERMS_URL: {
		schema: createPageUrlParser('RHEMON_TERMS_URL'),
		public: true,
		description: 'Terms of service of this instance. Without it, the footer shows no such link.'
	},
	RHEMON_PRIVACY_URL: {
		schema: createPageUrlParser('RHEMON_PRIVACY_URL'),
		public: true,
		description: 'Privacy policy of this instance. Without it, the footer shows no such link.'
	},
	RHEMON_LEGAL_NOTICE_URL: {
		schema: createPageUrlParser('RHEMON_LEGAL_NOTICE_URL'),
		public: true,
		description: 'Legal notice of this instance. Without it, the footer shows no such link.'
	},
	RHEMON_SOURCE_CODE_URL: {
		schema: createPageUrlParser('RHEMON_SOURCE_CODE_URL'),
		public: true,
		description:
			'Source code of the running version. Without it, the footer links to the official Rhemon repository.'
	},
	RHEMON_STUDIO_ENABLED: {
		schema: parseStudioSwitch,
		public: true,
		description:
			'Enables Studio, the article editor, only when set to true. Without a value it stays off.'
	},
	ESCARP_API_URL: {
		schema: rejectRenamedVariable,
		description: 'Former name of RHEMON_API_URL. The application does not start while it is set.'
	}
});
