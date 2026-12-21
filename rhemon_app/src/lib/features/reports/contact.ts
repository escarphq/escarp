// SPDX-License-Identifier: AGPL-3.0-only

import { isRecord } from '#lib/api/client.ts';

export interface ReportContact {
	email?: string;
	url?: string;
	form: boolean;
}

export type ReportContactLoad =
	{ status: 'ready'; contact: ReportContact } | { status: 'unavailable' };

const MAX_EMAIL_LENGTH = 254;
const MAX_URL_LENGTH = 2000;
const DOMAIN_LABEL = '[A-Za-z0-9](?:[A-Za-z0-9-]*[A-Za-z0-9])?';
const EMAIL_ADDRESS = new RegExp(`^[A-Za-z0-9._+-]+@${DOMAIN_LABEL}(?:\\.${DOMAIN_LABEL})+$`);
const IPV4_ADDRESS = /^(\d{1,3})\.(\d{1,3})\.(\d{1,3})\.(\d{1,3})$/;
const LOOPBACK_FIRST_OCTET = 127;
const PRIVATE_FIRST_OCTET = 10;
const LINK_LOCAL_FIRST_OCTET = 169;
const LINK_LOCAL_SECOND_OCTET = 254;
const PRIVATE_172_FIRST_OCTET = 172;
const PRIVATE_172_FIRST = 16;
const PRIVATE_172_LAST = 31;
const PRIVATE_192_FIRST_OCTET = 192;
const PRIVATE_192_SECOND_OCTET = 168;

export function readReportContact(body: unknown, appUrl: URL): ReportContact | null {
	if (!isRecord(body)) return null;
	const contact: ReportContact = { form: body.form === true };
	const email = readEmail(body.email);
	if (email) contact.email = email;
	const url = readContactUrl(body.url, appUrl);
	if (url) contact.url = url;
	return contact;
}

export function hasAlternativeContact(contact: ReportContact): boolean {
	return contact.email !== undefined || contact.url !== undefined;
}

function readEmail(value: unknown): string | undefined {
	if (typeof value !== 'string' || value.length > MAX_EMAIL_LENGTH) return undefined;
	return EMAIL_ADDRESS.test(value) ? value : undefined;
}

function readContactUrl(value: unknown, appUrl: URL): string | undefined {
	if (typeof value !== 'string' || value.length > MAX_URL_LENGTH) return undefined;
	const url = URL.parse(value);
	if (!url || url.username !== '' || url.password !== '') return undefined;
	if (url.protocol === 'https:') return url.href;
	return url.protocol === 'http:' && isLocalHttpOrigin(appUrl) ? url.href : undefined;
}

function isLocalHttpOrigin(appUrl: URL): boolean {
	if (appUrl.protocol !== 'http:') return false;
	const host = appUrl.hostname;
	if (host === 'localhost' || host.endsWith('.localhost') || host === '[::1]') return true;
	return isLocalIpv4(host);
}

function isLocalIpv4(host: string): boolean {
	const match = IPV4_ADDRESS.exec(host);
	if (!match) return false;
	const [first, second] = [Number(match[1]), Number(match[2])];
	return (
		first === LOOPBACK_FIRST_OCTET ||
		first === PRIVATE_FIRST_OCTET ||
		(first === PRIVATE_192_FIRST_OCTET && second === PRIVATE_192_SECOND_OCTET) ||
		(first === LINK_LOCAL_FIRST_OCTET && second === LINK_LOCAL_SECOND_OCTET) ||
		(first === PRIVATE_172_FIRST_OCTET && second >= PRIVATE_172_FIRST && second <= PRIVATE_172_LAST)
	);
}
