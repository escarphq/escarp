// SPDX-License-Identifier: AGPL-3.0-only

import { isRecord } from '#lib/api/client.ts';

export const MAX_COMMENT_CHARACTERS = 5000;
export const MAX_COMMENT_BLOCKS = 50;
export const MAX_COMMENT_ITEMS = 100;
export const MAX_COMMENT_RUNS = 500;
export const COUNTER_THRESHOLD = 4500;

const WEB_PROTOCOLS: ReadonlySet<string> = new Set(['http:', 'https:']);
const MAX_HREF_LENGTH = 2000;
const FORBIDDEN_HREF_CHARACTERS = /[\p{Cc}\p{White_Space}]/u;

export type CommentMark = { type: 'emphasis' | 'strong' | 'code' } | { type: 'link'; href: string };

export interface CommentRun {
	text: string;
	marks: CommentMark[];
}

export interface CommentListItem {
	content: CommentRun[];
}

export type CommentBlock =
	| { type: 'paragraph'; content: CommentRun[] }
	| { type: 'list'; ordered: boolean; items: CommentListItem[] };

export interface ReadBody {
	blocks: CommentBlock[];
	unsupported: boolean;
}

export type BodyProblem =
	'empty' | 'too_long' | 'too_many_blocks' | 'too_many_items' | 'too_many_runs';

export function isWebLink(href: string): boolean {
	if (href.length > MAX_HREF_LENGTH || FORBIDDEN_HREF_CHARACTERS.test(href)) return false;
	const url = URL.parse(href);
	return (
		url !== null &&
		WEB_PROTOCOLS.has(url.protocol) &&
		url.hostname !== '' &&
		url.username === '' &&
		url.password === '' &&
		url.href.length <= MAX_HREF_LENGTH
	);
}

export function readCommentBody(value: unknown): ReadBody | null {
	if (!Array.isArray(value)) return null;
	const blocks: CommentBlock[] = [];
	let unsupported = false;
	for (const entry of value) {
		const reading = readBlock(entry);
		if (reading === null) return null;
		if (reading.block) blocks.push(reading.block);
		unsupported ||= reading.unsupported;
	}
	return { blocks, unsupported };
}

interface BlockReading {
	block: CommentBlock | null;
	unsupported: boolean;
}

function readBlock(value: unknown): BlockReading | null {
	if (!isRecord(value) || typeof value.type !== 'string') return null;
	if (value.type === 'list') return readList(value);
	if (value.type !== 'paragraph') return { block: null, unsupported: true };
	const content = readRuns(value.content);
	if (content === null) return null;
	return { block: { type: 'paragraph', content: content.runs }, unsupported: content.unsupported };
}

function readList(value: Record<string, unknown>): BlockReading | null {
	if (typeof value.ordered !== 'boolean' || !Array.isArray(value.items)) return null;
	const items: CommentListItem[] = [];
	let unsupported = false;
	for (const entry of value.items) {
		if (!isRecord(entry)) return null;
		const content = readRuns(entry.content);
		if (content === null) return null;
		items.push({ content: content.runs });
		unsupported ||= content.unsupported;
	}
	return { block: { type: 'list', ordered: value.ordered, items }, unsupported };
}

function readRuns(value: unknown): { runs: CommentRun[]; unsupported: boolean } | null {
	if (!Array.isArray(value)) return null;
	const runs: CommentRun[] = [];
	let unsupported = false;
	for (const entry of value) {
		if (!isRecord(entry) || typeof entry.type !== 'string') return null;
		if (entry.type !== 'text') {
			unsupported = true;
			continue;
		}
		if (typeof entry.text !== 'string') return null;
		const marks = readMarks(entry.marks);
		if (marks === null) return null;
		runs.push({ text: entry.text, marks: marks.marks });
		unsupported ||= marks.unsupported;
	}
	return { runs, unsupported };
}

function readMarks(value: unknown): { marks: CommentMark[]; unsupported: boolean } | null {
	if (value === undefined || value === null) return { marks: [], unsupported: false };
	if (!Array.isArray(value)) return null;
	const marks: CommentMark[] = [];
	let unsupported = false;
	for (const entry of value) {
		if (!isRecord(entry) || typeof entry.type !== 'string') return null;
		if (entry.type === 'emphasis' || entry.type === 'strong' || entry.type === 'code') {
			marks.push({ type: entry.type });
		} else if (entry.type === 'link') {
			if (typeof entry.href === 'string' && isWebLink(entry.href)) {
				marks.push({ type: 'link', href: entry.href });
			} else {
				unsupported = true;
			}
		} else {
			unsupported = true;
		}
	}
	return { marks, unsupported };
}

export function writeCommentBody(blocks: readonly CommentBlock[]): unknown[] {
	return blocks.map((block) =>
		block.type === 'paragraph'
			? { type: 'paragraph', content: block.content.map(writeRun) }
			: {
					type: 'list',
					ordered: block.ordered,
					items: block.items.map((item) => ({ content: item.content.map(writeRun) }))
				}
	);
}

function writeRun(run: CommentRun): Record<string, unknown> {
	const text = { type: 'text', text: run.text };
	return run.marks.length === 0 ? text : { ...text, marks: run.marks };
}

function listRuns(blocks: readonly CommentBlock[]): CommentRun[][] {
	return blocks.flatMap((block) =>
		block.type === 'paragraph' ? [block.content] : block.items.map((item) => item.content)
	);
}

export function readPlainText(blocks: readonly CommentBlock[]): string {
	return listRuns(blocks)
		.map((runs) => runs.map((run) => run.text).join(''))
		.join(' ');
}

export function countCommentCharacters(blocks: readonly CommentBlock[]): number {
	let total = 0;
	for (const runs of listRuns(blocks)) {
		for (const run of runs) total += [...run.text].length;
	}
	return total;
}

export function findBodyProblem(blocks: readonly CommentBlock[]): BodyProblem | null {
	const runs = listRuns(blocks);
	const hasText = runs.some((content) => content.some((run) => run.text.trim() !== ''));
	if (!hasText) return 'empty';
	if (blocks.length > MAX_COMMENT_BLOCKS) return 'too_many_blocks';
	const itemCount = blocks.reduce(
		(count, block) => count + (block.type === 'list' ? block.items.length : 0),
		0
	);
	if (itemCount > MAX_COMMENT_ITEMS) return 'too_many_items';
	if (runs.reduce((count, content) => count + content.length, 0) > MAX_COMMENT_RUNS) {
		return 'too_many_runs';
	}
	return countCommentCharacters(blocks) > MAX_COMMENT_CHARACTERS ? 'too_long' : null;
}
