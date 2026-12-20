// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { variables } from './env.ts';

const PAGE_VARIABLES = [
	'RHEMON_TERMS_URL',
	'RHEMON_PRIVACY_URL',
	'RHEMON_LEGAL_NOTICE_URL'
] as const;

function readVariable(name: (typeof PAGE_VARIABLES)[number], value: string | undefined) {
	return variables[name].schema['~standard'].validate(value);
}

describe.each(PAGE_VARIABLES)('%s', (name) => {
	it.each([undefined, '', ' \t'])('is not configured with %j', (value) => {
		expect(readVariable(name, value)).toEqual({ value: undefined });
	});

	it('keeps the complete address', () => {
		const address = 'https://wiki.example/legal/terms?lang=en#contact';

		expect(readVariable(name, ` ${address} `)).toEqual({ value: address });
	});

	it.each([
		'/terms',
		'wiki.example/terms',
		'javascript:alert(1)',
		'mailto:legal@wiki.example',
		'https://operator:secret@wiki.example/terms'
	])('rejects %s without repeating it', (value) => {
		expect(readVariable(name, value)).toEqual({
			issues: [{ message: `${name} must be a complete http or https URL without credentials.` }]
		});
	});
});
