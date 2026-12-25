// SPDX-License-Identifier: AGPL-3.0-only

import {
	getApiJson,
	interpretResult,
	isRecord,
	readAll,
	type ApiOutcome,
	type ApiPath
} from '#lib/api/client.ts';
import { readOptionalTimestamp, readTimestamp } from '#lib/api/timestamps.ts';
import { readExternalUrl } from '#lib/features/media/api.ts';
import { readCursorPage, type CursorPage } from '../cursor-list.svelte.ts';
import { readActor, readIdentityReference, type IdentityReference } from '../identities/api.ts';
import { readOptionalText } from '../notice/record.ts';
import { isOneOf } from '../reports/types.ts';
import { sendConsoleChange } from '../send-change.ts';
import { readCount } from '../values.ts';

export const BOT_STATES = ['active', 'paused', 'disabled', 'retired'] as const;
export const BOT_CAPABILITIES = ['articles.create', 'articles.edit'] as const;

export type BotState = (typeof BOT_STATES)[number];
export type BotCapability = (typeof BOT_CAPABILITIES)[number];

export interface BotGrant {
	capability: string;
	grantedAt: string;
	grantedBy: IdentityReference | null;
	note: string | null;
}

export interface BotEndedGrant {
	capability: string;
	grantedAt: string;
	endedAt: string;
	endedBy: IdentityReference | null;
	note: string | null;
}

export interface BotRequest {
	id: string;
	capability: string;
	reason: string;
	requestedAt: string;
}

export interface BotDecision extends BotRequest {
	decision: string;
	decidedAt: string;
	decidedBy: IdentityReference | null;
	note: string | null;
}

export interface BotDisablement {
	disabledAt: string;
	disabledBy: IdentityReference | null;
	reason: string;
}

export interface Bot {
	id: string;
	username: string;
	owner: IdentityReference;
	description: string;
	sourceUrl: string | null;
	state: BotState;
	pausedAt: string | null;
	disabled: BotDisablement | null;
	retiredAt: string | null;
	capabilities: readonly BotGrant[];
	endedCapabilities: readonly BotEndedGrant[];
	openRequests: readonly BotRequest[];
	lastDecisions: readonly BotDecision[];
	activeTokens: number;
	lastUsedAt: string | null;
	rulesVersion: string;
	rulesAccepted: boolean;
	createdAt: string;
	version: number;
}

export interface BotFilter {
	state: BotState | null;
	openRequests: boolean;
	owner: IdentityReference | null;
}

const BOT_PAGE_SIZE = 25;
const SOURCE_LINK_PROTOCOL = 'https:';

function readGrant(value: unknown): BotGrant | null {
	if (!isRecord(value) || typeof value.capability !== 'string') return null;
	const grantedAt = readTimestamp(value.granted_at);
	const grantedBy = readActor(value.granted_by);
	const note = readOptionalText(value.note);
	if (grantedAt === null || grantedBy === undefined || note === undefined) return null;
	return { capability: value.capability, grantedAt, grantedBy, note };
}

function readEndedGrant(value: unknown): BotEndedGrant | null {
	if (!isRecord(value) || typeof value.capability !== 'string') return null;
	const grantedAt = readTimestamp(value.granted_at);
	const endedAt = readTimestamp(value.ended_at);
	const endedBy = readActor(value.ended_by);
	const note = readOptionalText(value.note);
	if (grantedAt === null || endedAt === null || endedBy === undefined || note === undefined) {
		return null;
	}
	return { capability: value.capability, grantedAt, endedAt, endedBy, note };
}

function readRequest(value: unknown): BotRequest | null {
	if (!isRecord(value)) return null;
	const { id, capability, reason } = value;
	const requestedAt = readTimestamp(value.requested_at);
	if (typeof id !== 'string' || typeof capability !== 'string') return null;
	if (typeof reason !== 'string' || requestedAt === null) return null;
	return { id, capability, reason, requestedAt };
}

function readDecision(value: unknown): BotDecision | null {
	const request = readRequest(value);
	if (request === null || !isRecord(value) || typeof value.decision !== 'string') return null;
	const decidedAt = readTimestamp(value.decided_at);
	const decidedBy = readActor(value.decided_by);
	const note = readOptionalText(value.note);
	if (decidedAt === null || decidedBy === undefined || note === undefined) return null;
	return { ...request, decision: value.decision, decidedAt, decidedBy, note };
}

function readDisablement(value: unknown): BotDisablement | null | undefined {
	if (value === null) return null;
	if (!isRecord(value) || typeof value.reason !== 'string') return undefined;
	const disabledAt = readTimestamp(value.disabled_at);
	const disabledBy = readActor(value.disabled_by);
	if (disabledAt === null || disabledBy === undefined) return undefined;
	return { disabledAt, disabledBy, reason: value.reason };
}

export function readBot(value: unknown): Bot | null {
	if (!isRecord(value)) return null;
	const { id, username, description, rules_version: rulesVersion, state, version } = value;
	const owner = readIdentityReference(value.owner);
	const sourceUrl = readOptionalText(value.source_url);
	const pausedAt = readOptionalTimestamp(value.paused_at);
	const disabled = readDisablement(value.disabled);
	const retiredAt = readOptionalTimestamp(value.retired_at);
	const capabilities = readAll(value.capabilities, readGrant);
	const endedCapabilities =
		value.ended_capabilities === undefined ? [] : readAll(value.ended_capabilities, readEndedGrant);
	const openRequests = readAll(value.open_requests, readRequest);
	const lastDecisions = readAll(value.last_decisions, readDecision);
	const activeTokens = readCount(value.active_tokens);
	const lastUsedAt = readOptionalTimestamp(value.last_used_at);
	const createdAt = readTimestamp(value.created_at);
	if (typeof id !== 'string' || typeof username !== 'string') return null;
	if (typeof description !== 'string' || typeof rulesVersion !== 'string') return null;
	if (owner === null || sourceUrl === undefined || !isOneOf(BOT_STATES, state)) return null;
	if (pausedAt === undefined || disabled === undefined || retiredAt === undefined) return null;
	if (capabilities === null || endedCapabilities === null) return null;
	if (openRequests === null || lastDecisions === null) return null;
	if (activeTokens === null || lastUsedAt === undefined || createdAt === null) return null;
	if (typeof version !== 'number' || !Number.isInteger(version)) return null;
	return {
		id,
		username,
		owner,
		description,
		sourceUrl,
		state,
		pausedAt,
		disabled,
		retiredAt,
		capabilities,
		endedCapabilities,
		openRequests,
		lastDecisions,
		activeTokens,
		lastUsedAt,
		rulesVersion,
		rulesAccepted: value.rules_accepted === true,
		createdAt,
		version
	};
}

export function readBotSourceLink(sourceUrl: string | null): string | null {
	const url = readExternalUrl(sourceUrl);
	if (url === undefined) return null;
	const { protocol, username, password } = new URL(url);
	return protocol === SOURCE_LINK_PROTOCOL && username === '' && password === '' ? url : null;
}

function readBotResponse(body: unknown): Bot | null {
	return isRecord(body) ? readBot(body.bot) : null;
}

function readRevokedTokens(body: unknown): number | null {
	return isRecord(body) ? readCount(body.revoked) : null;
}

export function createBotQuery(filter: BotFilter, cursor: string | null): string {
	const query = new URLSearchParams({ limit: String(BOT_PAGE_SIZE) });
	if (filter.state) query.set('state', filter.state);
	if (filter.openRequests) query.set('request', 'open');
	if (filter.owner) query.set('owner', filter.owner.id);
	if (cursor !== null) query.set('cursor', cursor);
	return query.toString();
}

function botPath(botId: string): ApiPath {
	return `/api/v1/bots/${encodeURIComponent(botId)}`;
}

function grantPath(botId: string, capability: string): ApiPath {
	return `${botPath(botId)}/grants/${encodeURIComponent(capability)}`;
}

export async function loadBots(
	filter: BotFilter,
	cursor: string | null
): Promise<ApiOutcome<CursorPage<Bot>>> {
	return interpretResult(
		await getApiJson(`/api/v1/bots?${createBotQuery(filter, cursor)}`),
		(body) => readCursorPage(body, 'bots', readBot)
	);
}

export async function loadBot(botId: string): Promise<ApiOutcome<Bot>> {
	return interpretResult(await getApiJson(botPath(botId)), readBotResponse);
}

export async function grantBotCapability(
	botId: string,
	capability: string,
	note: string | null
): Promise<ApiOutcome<Bot>> {
	const payload = note === null ? undefined : { note };
	return interpretResult(
		await sendConsoleChange('PUT', grantPath(botId, capability), payload),
		readBotResponse
	);
}

export async function revokeBotCapability(
	botId: string,
	capability: string,
	note: string | null
): Promise<ApiOutcome<Bot>> {
	const payload = note === null ? undefined : { note };
	return interpretResult(
		await sendConsoleChange('DELETE', grantPath(botId, capability), payload),
		readBotResponse
	);
}

export async function declineBotRequest(
	botId: string,
	requestId: string,
	note: string
): Promise<ApiOutcome<Bot>> {
	return interpretResult(
		await sendConsoleChange(
			'POST',
			`${botPath(botId)}/capability-requests/${encodeURIComponent(requestId)}/decline`,
			{ note }
		),
		readBotResponse
	);
}

export async function disableBot(botId: string, reason: string): Promise<ApiOutcome<Bot>> {
	return interpretResult(
		await sendConsoleChange('POST', `${botPath(botId)}/disable`, { reason }),
		readBotResponse
	);
}

export async function enableBot(botId: string): Promise<ApiOutcome<Bot>> {
	return interpretResult(
		await sendConsoleChange('POST', `${botPath(botId)}/enable`),
		readBotResponse
	);
}

export async function retireBot(botId: string): Promise<ApiOutcome<Bot>> {
	return interpretResult(
		await sendConsoleChange('POST', `${botPath(botId)}/retire`),
		readBotResponse
	);
}

export async function revokeBotTokens(botId: string): Promise<ApiOutcome<number>> {
	return interpretResult(
		await sendConsoleChange('DELETE', `${botPath(botId)}/tokens`),
		readRevokedTokens
	);
}
