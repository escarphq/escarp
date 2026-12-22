// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { variables } from './env.ts';

const PAGE_VARIABLES = [
	'RHEMON_TERMS_URL',
	'RHEMON_PRIVACY_URL',
	'RHEMON_LEGAL_NOTICE_URL',
	'RHEMON_SOURCE_CODE_URL'
] as const;

function readVariable(
	name: (typeof PAGE_VARIABLES)[number] | 'RHEMON_STUDIO_ENABLED',
	value: string | undefined
) {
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

describe('RHEMON_STUDIO_ENABLED', () => {
	it.each([undefined, '', 'false'])('keeps Studio off with %j', (value) => {
		expect(readVariable('RHEMON_STUDIO_ENABLED', value)).toEqual({ value: false });
	});

	it('turns Studio on only with true', () => {
		expect(readVariable('RHEMON_STUDIO_ENABLED', 'true')).toEqual({ value: true });
	});

	it.each(['TRUE', 'True', '1', 'yes', 'on', ' true', 'true ', ' ', 'False', '0'])(
		'refuses to start with %j',
		(value) => {
			expect(readVariable('RHEMON_STUDIO_ENABLED', value)).toEqual({
				issues: [{ message: 'RHEMON_STUDIO_ENABLED must be true or false.' }]
			});
		}
	);
});
