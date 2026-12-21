// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { hasAlternativeContact, readReportContact } from './contact.ts';

const PUBLIC_APP = new URL('https://rhemon.example/report');

function readContact(body: unknown, app = PUBLIC_APP) {
	return readReportContact(body, app);
}

describe('readReportContact', () => {
	it('accepts a valid email address, an https address and the form flag', () => {
		expect(
			readContact({
				email: 'reports@rhemon.example',
				url: 'https://rhemon.example/form',
				form: true
			})
		).toEqual({ email: 'reports@rhemon.example', url: 'https://rhemon.example/form', form: true });
	});

	it('treats null and missing values as absent', () => {
		expect(readContact({ email: null, url: null })).toEqual({ form: false });
		expect(readContact({})).toEqual({ form: false });
	});

	it.each([
		'a b@example.com',
		'a@@example.com',
		'a@example',
		'a@b@example.com',
		'a\n@example.com',
		'',
		'a?cc=x@example.com',
		'a@example..com'
	])('ignores the email address %j', (email) => {
		expect(readContact({ email })).toEqual({ form: false });
	});

	it('ignores values that are not strings', () => {
		expect(readContact({ email: 5, url: ['https://a.example'], form: 'true' })).toEqual({
			form: false
		});
	});

	it.each([
		'http://operator.example/form',
		'https://user:secret@operator.example/form',
		'https://user@operator.example/form',
		'javascript:alert(1)',
		'/relative',
		'not a url',
		`https://operator.example/${'a'.repeat(2000)}`
	])('ignores the address %j on a public installation', (url) => {
		expect(readContact({ url })).toEqual({ form: false });
	});

	it.each([
		'http://localhost:5173/',
		'http://shop.localhost/',
		'http://127.0.0.1/',
		'http://127.4.5.6/',
		'http://[::1]:3000/',
		'http://10.1.2.3/',
		'http://172.16.0.1/',
		'http://172.31.255.255/',
		'http://192.168.1.1/',
		'http://169.254.1.1/'
	])('accepts http only when the app runs at %s', (origin) => {
		const url = 'http://operator.example/form';
		expect(readContact({ url }, new URL(`${origin}report`))).toEqual({
			url,
			form: false
		});
	});

	it.each([
		'http://172.15.0.1/',
		'http://172.32.0.1/',
		'http://192.169.0.1/',
		'http://11.0.0.1/',
		'http://example.com/',
		'https://localhost/'
	])('rejects http when the app runs at %s', (origin) => {
		expect(readContact({ url: 'http://operator.example/form' }, new URL(origin))).toEqual({
			form: false
		});
	});

	it.each([null, 'text', 5, undefined])('rejects the body %j', (body) => {
		expect(readContact(body)).toBeNull();
	});
});

describe('hasAlternativeContact', () => {
	it('is true when an email address or an address exists', () => {
		expect(hasAlternativeContact({ email: 'a@example.com', form: false })).toBe(true);
		expect(hasAlternativeContact({ url: 'https://a.example/', form: false })).toBe(true);
		expect(hasAlternativeContact({ form: true })).toBe(false);
	});
});
