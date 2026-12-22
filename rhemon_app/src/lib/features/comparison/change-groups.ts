// SPDX-License-Identifier: AGPL-3.0-only

import type { Change, SectionReference } from './api.ts';

export interface ElementChange {
	key: string;
	nodeType: string | null;
	changes: Change[];
}

export interface SectionChanges {
	key: string;
	section: SectionReference | null;
	sectionChange: Change | null;
	elements: ElementChange[];
}

export interface LayoutChange {
	key: string;
	change: Change;
	count: number;
}

export interface GroupedChanges {
	sections: SectionChanges[];
	sources: Change[];
	layout: LayoutChange[];
}

export const SOURCE_CHANGES_ANCHOR = 'source-changes';
export const LAYOUT_CHANGES_ANCHOR = 'layout-changes';

const COMPARABLE_TYPES: ReadonlySet<string | null> = new Set([
	'section',
	'heading',
	'text',
	'figure',
	'facts',
	'redacted'
]);

const COMPARABLE_ASPECTS: ReadonlySet<Change['aspect']> = new Set(['node', 'content', 'structure']);

export function groupChanges(changes: readonly Change[]): GroupedChanges {
	const comparable = changes.filter(isComparable);
	const sources = changes.filter(({ target }) => target === 'source');
	const rest = changes.filter((change) => change.target !== 'source' && !isComparable(change));
	return {
		sections: groupBySection(comparable),
		sources,
		layout: countLayoutChanges(rest)
	};
}

export function createSectionAnchor({ key }: SectionChanges): string {
	return `changes-${key}`;
}

export function listShownElements({ sectionChange, elements }: SectionChanges): ElementChange[] {
	return elements.filter(
		({ nodeType, changes }) =>
			nodeType !== 'heading' ||
			changes.some(({ aspect, action }) => aspect !== 'node' || action !== sectionChange?.action)
	);
}

export function isComparable({ target, nodeType, aspect }: Change): boolean {
	return target === 'node' && COMPARABLE_TYPES.has(nodeType) && COMPARABLE_ASPECTS.has(aspect);
}

function groupBySection(changes: readonly Change[]): SectionChanges[] {
	const headedSections = new Set(changes.map(({ section }) => section?.nodeId));
	const sectionChanges = new Map<string, Change>();
	const groups: SectionChanges[] = [];
	for (const change of changes) {
		if (isWholeSection(change) && headedSections.has(change.targetId ?? undefined)) {
			sectionChanges.set(change.targetId ?? '', change);
			continue;
		}
		const group = findOpenGroup(groups, change.section);
		addToElement(group, change);
	}
	for (const group of groups) {
		group.sectionChange = sectionChanges.get(group.section?.nodeId ?? '') ?? null;
	}
	return groups;
}

function isWholeSection({ nodeType, action }: Change): boolean {
	return nodeType === 'section' && (action === 'added' || action === 'removed');
}

function findOpenGroup(groups: SectionChanges[], section: SectionReference | null): SectionChanges {
	const last = groups.at(-1);
	if (last && last.section?.nodeId === section?.nodeId) return last;
	const group: SectionChanges = {
		key: `${section?.nodeId ?? ''}:${groups.length}`,
		section,
		sectionChange: null,
		elements: []
	};
	groups.push(group);
	return group;
}

function addToElement({ elements }: SectionChanges, change: Change): void {
	const last = elements.at(-1);
	if (last && change.targetId !== null && last.changes[0].targetId === change.targetId) {
		last.changes.push(change);
		return;
	}
	elements.push({ key: change.id, nodeType: change.nodeType, changes: [change] });
}

function countLayoutChanges(changes: readonly Change[]): LayoutChange[] {
	const counted = new Map<string, LayoutChange>();
	for (const change of changes) {
		const key = [change.target, change.nodeType, change.aspect, change.action].join(':');
		const known = counted.get(key);
		if (known) known.count += 1;
		else counted.set(key, { key, change, count: 1 });
	}
	return [...counted.values()];
}
