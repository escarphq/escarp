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
import { sendAccountChange } from '#lib/features/account-settings/api.ts';

export const BOT_CAPABILITIES = ['articles.create', 'articles.edit'] as const;
const BOT_STATES = ['active', 'paused', 'disabled', 'retired'] as const;
const REQUEST_DECISIONS = ['granted', 'declined', 'withdrawn'] as const;
const TOKEN_STATES = ['active', 'expired', 'revoked'] as const;
const TOKEN_REVOCATION_REASONS = [
	'owner',
	'moderation',
	'retired',
	'password_reset',
	'password_change'
] as const;
export const TOKEN_LIFETIMES_IN_DAYS = [30, 90, 180, 365] as const;
export const DEFAULT_TOKEN_LIFETIME_IN_DAYS = 90;

const TOKEN_SECRET_PATTERN = /^rbt_[0-9a-f]{72}$/;

export type BotCapability = (typeof BOT_CAPABILITIES)[number];
export type BotState = (typeof BOT_STATES)[number];
export type RequestDecision = (typeof REQUEST_DECISIONS)[number];
export type TokenState = (typeof TOKEN_STATES)[number];
export type TokenRevocationReason = (typeof TOKEN_REVOCATION_REASONS)[number];
export type TokenLifetime = (typeof TOKEN_LIFETIMES_IN_DAYS)[number] | null;

export interface BotGrant {
	capability: BotCapability;
	grantedAt: string;
	note: string | null;
}

export interface BotEndedGrant {
	capability: BotCapability;
	grantedAt: string;
	endedAt: string;
	note: string | null;
}

export interface BotCapabilityRequest {
	id: string;
	capability: BotCapability;
	reason: string;
	requestedAt: string;
}

export interface BotRequestDecision extends BotCapabilityRequest {
	decision: RequestDecision;
	decidedAt: string;
	note: string | null;
}

export interface BotDisablement {
	disabledAt: string;
	reason: string;
}

export interface Bot {
	id: string;
	username: string;
	description: string;
	sourceUrl: string | null;
	state: BotState;
	pausedAt: string | null;
	disabled: BotDisablement | null;
	retiredAt: string | null;
	capabilities: BotGrant[];
	endedCapabilities: BotEndedGrant[];
	openRequests: BotCapabilityRequest[];
	lastDecisions: BotRequestDecision[];
	activeTokens: number;
	lastUsedAt: string | null;
	createdAt: string;
	version: number;
	rulesAccepted: boolean;
}

export interface OwnBots {
	bots: Bot[];
	currentRulesVersion: string | null;
}

export interface BotToken {
	id: string;
	name: string;
	scopes: BotCapability[];
	state: TokenState;
	lastFour: string;
	createdAt: string;
	expiresAt: string | null;
	lastUsedAt: string | null;
	revokedAt: string | null;
	revocationReason: TokenRevocationReason | null;
}

export interface CreatedBotToken {
	token: BotToken;
	secret: string;
}

export interface NewBot {
	username: string;
	description: string;
	sourceUrl: string | null;
}

export interface BotChanges {
	description: string;
	sourceUrl: string | null;
}

export interface NewBotToken {
	name: string;
	scopes: readonly BotCapability[];
	expiresInDays: TokenLifetime;
	currentPassword: string;
}

export async function loadOwnBots(): Promise<ApiOutcome<OwnBots>> {
	return interpretResult(await getApiJson('/api/v1/account/bots'), readOwnBots);
}

export async function loadBot(botId: string): Promise<ApiOutcome<Bot>> {
	return interpretResult(await getApiJson(botPath(botId)), readBotResponse);
}

export async function createBot(bot: NewBot, rulesVersion: string): Promise<ApiOutcome<Bot>> {
	const result = await sendAccountChange('POST', '/api/v1/bots', {
		username: bot.username,
		description: bot.description,
		source_url: bot.sourceUrl,
		rules: { version: rulesVersion }
	});
	return interpretResult(result, readBotResponse);
}

export async function updateBot(
	botId: string,
	version: number,
	changes: BotChanges
): Promise<ApiOutcome<Bot>> {
	const result = await sendAccountChange('PATCH', botPath(botId), {
		version,
		description: changes.description,
		source_url: changes.sourceUrl
	});
	return interpretResult(result, readBotResponse);
}

export async function pauseBot(botId: string): Promise<ApiOutcome<Bot>> {
	return interpretResult(
		await sendAccountChange('PUT', `${botPath(botId)}/pause`),
		readBotResponse
	);
}

export async function resumeBot(botId: string): Promise<ApiOutcome<Bot>> {
	return interpretResult(
		await sendAccountChange('DELETE', `${botPath(botId)}/pause`),
		readBotResponse
	);
}

export async function retireBot(botId: string): Promise<ApiOutcome<Bot>> {
	return interpretResult(
		await sendAccountChange('POST', `${botPath(botId)}/retire`),
		readBotResponse
	);
}

export async function requestCapability(
	botId: string,
	capability: BotCapability,
	reason: string
): Promise<ApiOutcome<BotCapabilityRequest>> {
	const result = await sendAccountChange('POST', `${botPath(botId)}/capability-requests`, {
		capability,
		reason
	});
	return interpretResult(result, (body) =>
		isRecord(body) ? readCapabilityRequest(body.request) : null
	);
}

export async function loadBotTokens(botId: string): Promise<ApiOutcome<BotToken[]>> {
	return interpretResult(await getApiJson(`${botPath(botId)}/tokens`), (body) =>
		isRecord(body) ? readAll(body.tokens, readBotToken) : null
	);
}

export async function createBotToken(
	botId: string,
	token: NewBotToken
): Promise<ApiOutcome<CreatedBotToken>> {
	const result = await sendAccountChange('POST', `${botPath(botId)}/tokens`, {
		name: token.name,
		scopes: token.scopes,
		expires_in_days: token.expiresInDays,
		current_password: token.currentPassword
	});
	return interpretResult(result, readCreatedBotToken);
}

export async function revokeBotToken(botId: string, tokenId: string): Promise<ApiOutcome<null>> {
	const result = await sendAccountChange(
		'DELETE',
		`${botPath(botId)}/tokens/${encodeURIComponent(tokenId)}`
	);
	return result.ok ? { ok: true, value: null } : result;
}

export async function revokeAllBotTokens(botId: string): Promise<ApiOutcome<number>> {
	return interpretResult(await sendAccountChange('DELETE', `${botPath(botId)}/tokens`), (body) =>
		isRecord(body) && typeof body.revoked === 'number' ? body.revoked : null
	);
}

export function isUsable(bot: Bot): boolean {
	return bot.state === 'active' || bot.state === 'paused';
}

export function acceptsNewAccess(bot: Bot): boolean {
	return isUsable(bot) && bot.rulesAccepted;
}

function botPath(botId: string): ApiPath {
	return `/api/v1/bots/${encodeURIComponent(botId)}`;
}

function isOneOf<Value extends string>(values: readonly Value[], value: unknown): value is Value {
	return typeof value === 'string' && (values as readonly string[]).includes(value);
}

function readOptionalString(value: unknown): string | null | undefined {
	if (value === null) return null;
	return typeof value === 'string' ? value : undefined;
}

function readOwnBots(body: unknown): OwnBots | null {
	if (!isRecord(body)) return null;
	const bots = readAll(body.bots, readBot);
	const { current_rules_version: currentRulesVersion } = body;
	if (bots === null) return null;
	return {
		bots,
		currentRulesVersion: typeof currentRulesVersion === 'string' ? currentRulesVersion : null
	};
}

function readBotResponse(body: unknown): Bot | null {
	return isRecord(body) ? readBot(body.bot) : null;
}

export function readBot(value: unknown): Bot | null {
	if (!isRecord(value)) return null;
	const { id, username, description, state, active_tokens: activeTokens, version } = value;
	const sourceUrl = readOptionalString(value.source_url);
	const pausedAt = readOptionalTimestamp(value.paused_at);
	const disabled = readDisablement(value.disabled);
	const retiredAt = readOptionalTimestamp(value.retired_at);
	const capabilities = readAll(value.capabilities, readGrant);
	const endedCapabilities =
		value.ended_capabilities === undefined ? [] : readAll(value.ended_capabilities, readEndedGrant);
	const openRequests = readAll(value.open_requests, readCapabilityRequest);
	const lastDecisions = readAll(value.last_decisions, readDecision);
	const lastUsedAt = readOptionalTimestamp(value.last_used_at);
	const createdAt = readTimestamp(value.created_at);
	if (
		typeof id !== 'string' ||
		typeof username !== 'string' ||
		typeof description !== 'string' ||
		!isOneOf(BOT_STATES, state) ||
		typeof activeTokens !== 'number' ||
		typeof version !== 'number' ||
		sourceUrl === undefined ||
		pausedAt === undefined ||
		disabled === undefined ||
		retiredAt === undefined ||
		capabilities === null ||
		endedCapabilities === null ||
		openRequests === null ||
		lastDecisions === null ||
		lastUsedAt === undefined ||
		createdAt === null
	) {
		return null;
	}
	return {
		id,
		username,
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
		createdAt,
		version,
		rulesAccepted: value.rules_accepted === true
	};
}

function readDisablement(value: unknown): BotDisablement | null | undefined {
	if (value === null) return null;
	if (!isRecord(value)) return undefined;
	const disabledAt = readTimestamp(value.disabled_at);
	if (disabledAt === null || typeof value.reason !== 'string') return undefined;
	return { disabledAt, reason: value.reason };
}

function readGrant(value: unknown): BotGrant | null {
	if (!isRecord(value)) return null;
	const grantedAt = readTimestamp(value.granted_at);
	const note = readOptionalString(value.note);
	if (!isOneOf(BOT_CAPABILITIES, value.capability) || grantedAt === null || note === undefined) {
		return null;
	}
	return { capability: value.capability, grantedAt, note };
}

function readEndedGrant(value: unknown): BotEndedGrant | null {
	const grant = readGrant(value);
	if (grant === null || !isRecord(value)) return null;
	const endedAt = readTimestamp(value.ended_at);
	return endedAt === null ? null : { ...grant, endedAt };
}

function readCapabilityRequest(value: unknown): BotCapabilityRequest | null {
	if (!isRecord(value)) return null;
	const { id, capability, reason } = value;
	const requestedAt = readTimestamp(value.requested_at);
	if (
		typeof id !== 'string' ||
		!isOneOf(BOT_CAPABILITIES, capability) ||
		typeof reason !== 'string' ||
		requestedAt === null
	) {
		return null;
	}
	return { id, capability, reason, requestedAt };
}

function readDecision(value: unknown): BotRequestDecision | null {
	const request = readCapabilityRequest(value);
	if (request === null || !isRecord(value)) return null;
	const decidedAt = readTimestamp(value.decided_at);
	const note = readOptionalString(value.note);
	if (!isOneOf(REQUEST_DECISIONS, value.decision) || decidedAt === null || note === undefined) {
		return null;
	}
	return { ...request, decision: value.decision, decidedAt, note };
}

export function readBotToken(value: unknown): BotToken | null {
	if (!isRecord(value)) return null;
	const { id, name, scopes, state, last_four: lastFour } = value;
	const createdAt = readTimestamp(value.created_at);
	const expiresAt = readOptionalTimestamp(value.expires_at);
	const lastUsedAt = readOptionalTimestamp(value.last_used_at);
	const revokedAt = readOptionalTimestamp(value.revoked_at);
	const revocationReason = value.revocation_reason;
	if (
		typeof id !== 'string' ||
		typeof name !== 'string' ||
		!Array.isArray(scopes) ||
		!scopes.every((scope) => isOneOf(BOT_CAPABILITIES, scope)) ||
		!isOneOf(TOKEN_STATES, state) ||
		typeof lastFour !== 'string' ||
		createdAt === null ||
		expiresAt === undefined ||
		lastUsedAt === undefined ||
		revokedAt === undefined ||
		(revocationReason !== null && !isOneOf(TOKEN_REVOCATION_REASONS, revocationReason))
	) {
		return null;
	}
	return {
		id,
		name,
		scopes,
		state,
		lastFour,
		createdAt,
		expiresAt,
		lastUsedAt,
		revokedAt,
		revocationReason
	};
}

function readCreatedBotToken(body: unknown): CreatedBotToken | null {
	if (!isRecord(body)) return null;
	const token = readBotToken(body.token);
	const { secret } = body;
	if (token === null || typeof secret !== 'string' || !TOKEN_SECRET_PATTERN.test(secret)) {
		return null;
	}
	return { token, secret };
}
