// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { readPrefilledAddress, validateReport, type ReportValues } from './validation.ts';

const VALID: ReportValues = {
	category: 'privacy',
	targetUrl: 'https://rhemon.example/articles/granite',
	description: 'Contains my address.',
	contactEmail: 'ada@example.com'
};

describe('validateReport', () => {
	it('accepts a complete report', () => {
		expect(validateReport(VALID)).toEqual({});
	});

	it('reports every missing field', () => {
		expect(
			Object.keys(
				validateReport({ category: null, targetUrl: ' ', description: ' \n', contactEmail: '' })
			)
		).toEqual(['category', 'target_url', 'description', 'contact_email']);
	});

	it.each([
		'ftp://rhemon.example/',
		'granite',
		'javascript:alert(1)',
		'https://ada:secret@rhemon.example/',
		`https://a.example/${'a'.repeat(2000)}`
	])('rejects the address %j', (targetUrl) => {
		expect(validateReport({ ...VALID, targetUrl })).toHaveProperty('target_url');
	});

	it('limits the description to 5000 characters', () => {
		expect(validateReport({ ...VALID, description: 'a'.repeat(5000) })).toEqual({});
		expect(validateReport({ ...VALID, description: 'a'.repeat(5001) })).toHaveProperty(
			'description'
		);
	});

	it('limits the description to 100 lines', () => {
		const lines = (count: number) => Array.from({ length: count }, () => 'a').join('\r\n');
		expect(validateReport({ ...VALID, description: lines(100) })).toEqual({});
		expect(validateReport({ ...VALID, description: lines(101) })).toHaveProperty('description');
	});

	it('rejects an invalid email address', () => {
		expect(validateReport({ ...VALID, contactEmail: 'ada' })).toHaveProperty('contact_email');
	});
});

describe('readPrefilledAddress', () => {
	const location = (search: string) => new URL(`https://rhemon.example/report${search}`);

	it('accepts an address of the same origin', () => {
		const address = 'https://rhemon.example/articles/granite';
		expect(readPrefilledAddress(location(`?address=${encodeURIComponent(address)}`))).toBe(address);
	});

	it.each([
		'',
		'?address=https%3A%2F%2Fevil.example%2Fx',
		'?address=http%3A%2F%2Frhemon.example%2Fx',
		'?address=%2Farticles%2Fgranite',
		'?address=javascript%3Aalert(1)'
	])('ignores %j', (search) => {
		expect(readPrefilledAddress(location(search))).toBe('');
	});
});
