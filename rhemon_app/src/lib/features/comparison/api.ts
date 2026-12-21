// SPDX-License-Identifier: AGPL-3.0-only

import { isRecord, type ApiFetch } from '#lib/api/client.ts';
import {
	loadResource,
	readRevision,
	readSlug,
	readString,
	type ArticleHeading,
	type ArticleLoad,
	type RevisionInfo
} from '#lib/features/articles/api.ts';
import { readContentLanguage } from '#lib/features/documents/content-language.ts';

export type ChangeTarget = 'node' | 'source' | 'document';

export type ChangeAspect = 'node' | 'content' | 'structure' | 'presentation' | 'source' | 'unknown';

export type ChangeAction = 'added' | 'removed' | 'changed' | 'moved';

export type TextOperation = 'equal' | 'insert' | 'delete';

export type SegmentContent =
	| { kind: 'text'; text: string }
	| { kind: 'citation'; sources: string[]; locator?: string }
	| { kind: 'math'; tex: string; alt?: string }
	| { kind: 'redaction' };

export type TextSegment = SegmentContent & { operation: TextOperation };

export type Fragment = Readonly<Record<string, unknown>>;

export interface SectionReference {
	nodeId: string;
	title: string;
}

export interface Change {
	id: string;
	target: ChangeTarget;
	targetId: string | null;
	nodeType: string | null;
	aspect: ChangeAspect;
	action: ChangeAction;
	before: Fragment | null;
	after: Fragment | null;
	text: TextSegment[] | null;
	section: SectionReference | null;
	truncated: boolean;
}

export interface ComparedArticle extends ArticleHeading {
	id: string;
	titleRedacted?: boolean;
}

export interface Comparison {
	article: ComparedArticle;
	from: RevisionInfo | null;
	to: RevisionInfo;
	changes: Change[];
	truncated: boolean;
}

export interface ComparedVersions {
	from?: string;
	to: string;
}

const TARGETS: ReadonlySet<unknown> = new Set<ChangeTarget>(['node', 'source', 'document']);
const ASPECTS: ReadonlySet<unknown> = new Set<ChangeAspect>([
	'node',
	'content',
	'structure',
	'presentation',
	'source',
	'unknown'
]);
const ACTIONS: ReadonlySet<unknown> = new Set<ChangeAction>([
	'added',
	'removed',
	'changed',
	'moved'
]);
const OPERATIONS: ReadonlySet<unknown> = new Set<TextOperation>(['equal', 'insert', 'delete']);

export function loadComparison(
	fetch: ApiFetch,
	article: string,
	{ from, to }: ComparedVersions
): Promise<ArticleLoad<Comparison>> {
	const query = new URLSearchParams(from === undefined ? { to } : { from, to });
	return loadResource(
		fetch,
		`/api/v1/articles/${encodeURIComponent(article)}/comparison?${query.toString()}`,
		readComparison
	);
}

export async function loadComparedVersions(
	fetch: ApiFetch,
	article: string,
	versions: ComparedVersions
): Promise<ArticleLoad<Comparison>> {
	if (versions.from !== versions.to) return loadComparison(fetch, article, versions);
	const loaded = await loadComparison(fetch, article, { to: versions.to });
	if (!loaded.ok) return loaded;
	const { value } = loaded;
	return { ok: true, value: { ...value, from: value.to, changes: [], truncated: false } };
}

export function readComparison(body: unknown): Comparison | null {
	if (!isRecord(body) || !Array.isArray(body.changes)) return null;
	const article = readComparedArticle(body.article);
	const from = body.from === null ? null : readRevision(body.from);
	const to = readRevision(body.to);
	const changes = body.changes.map(readChange);
	if (article === null || to === null || (from === null && body.from !== null)) return null;
	if (typeof body.truncated !== 'boolean' || changes.includes(null)) return null;
	return { article, from, to, changes: changes as Change[], truncated: body.truncated };
}

function readComparedArticle(value: unknown): ComparedArticle | null {
	if (!isRecord(value)) return null;
	const id = readString(value.id);
	const slug = readSlug(value.slug);
	const title = readString(value.title);
	if (id === null || slug === null || title === null) return null;
	return {
		id,
		slug,
		title,
		language: readContentLanguage(value.language),
		titleRedacted: value.title_redacted === true ? true : undefined
	};
}

function readChange(value: unknown): Change | null {
	if (!isRecord(value)) return null;
	const id = readString(value.id);
	if (id === null) return null;
	return {
		id,
		target: readKnown(value.target, TARGETS, 'document'),
		targetId: readString(value.target_id),
		nodeType: readString(value.node_type),
		aspect: readKnown(value.aspect, ASPECTS, 'unknown'),
		action: readKnown(value.action, ACTIONS, 'changed'),
		before: readFragment(value.before),
		after: readFragment(value.after),
		text: readSegments(value.text),
		section: readSection(value.section),
		truncated: value.truncated === true
	};
}

function readKnown<Value extends string>(
	value: unknown,
	known: ReadonlySet<unknown>,
	fallback: Value
): Value {
	return known.has(value) ? (value as Value) : fallback;
}

function readFragment(value: unknown): Fragment | null {
	return isRecord(value) && !Array.isArray(value) ? value : null;
}

function readSection(value: unknown): SectionReference | null {
	if (!isRecord(value)) return null;
	const nodeId = readString(value.node_id);
	return nodeId === null ? null : { nodeId, title: readString(value.title) ?? '' };
}

function readSegments(value: unknown): TextSegment[] | null {
	if (!Array.isArray(value)) return null;
	const segments = value.map(readSegment);
	return segments.includes(null) ? null : (segments as TextSegment[]);
}

function readSegment(value: unknown): TextSegment | null {
	if (!isRecord(value) || !OPERATIONS.has(value.operation)) return null;
	const operation = value.operation as TextOperation;
	if (value.kind === 'redaction') return { operation, kind: 'redaction' };
	if (value.kind === 'text' && typeof value.text === 'string') {
		return { operation, kind: 'text', text: value.text };
	}
	if (value.kind === 'math' && typeof value.tex === 'string') {
		return { operation, kind: 'math', tex: value.tex, alt: readString(value.alt) ?? undefined };
	}
	if (value.kind !== 'citation' || !Array.isArray(value.sources)) return null;
	return {
		operation,
		kind: 'citation',
		sources: value.sources.filter((source): source is string => typeof source === 'string'),
		locator: readString(value.locator) ?? undefined
	};
}
