// SPDX-License-Identifier: AGPL-3.0-only

import { SvelteMap, SvelteSet } from 'svelte/reactivity';
import type { ArticleHistory } from './article-history.ts';
import {
	describeOutlineItem,
	listNestedIds,
	type ElementKind,
	type OutlineItem
} from './outline.ts';
import type { ArticleTargets, ElementTargets, ProfileTargets, RevisionTargets } from './request.ts';

export interface SelectedElement {
	id: string;
	kind: ElementKind;
	text: string;
	version: string | null;
}

export type ElementMode = 'none' | 'parts' | 'everything';
export type VersionScope = 'every' | 'earlier' | 'chosen';

function resolveElements(
	mode: ElementMode,
	elements: ReadonlyMap<string, SelectedElement>
): ElementTargets | null {
	if (mode === 'everything') return 'all';
	return mode === 'parts' && elements.size > 0 ? [...elements.keys()] : null;
}

export class ArticleSelection {
	mode = $state<ElementMode>('parts');
	scope = $state<VersionScope | null>(null);
	readonly elements = new SvelteMap<string, SelectedElement>();
	readonly versions = new SvelteSet<string>();
	readonly summaries = new SvelteSet<string>();
	readonly addresses = new SvelteSet<string>();
	readonly reasons = new SvelteSet<string>();
	readonly media = new SvelteSet<string>();

	get removesText(): boolean {
		return resolveElements(this.mode, this.elements) !== null;
	}

	#resolveVersions(history: ArticleHistory): RevisionTargets {
		if (this.scope === 'every') return history.versions.map((version) => version.id);
		if (this.scope === 'earlier') return 'all';
		return [...this.versions];
	}

	toTargets(history: ArticleHistory): ArticleTargets {
		const elements = resolveElements(this.mode, this.elements);
		return {
			revisions: elements === null ? [] : this.#resolveVersions(history),
			elements,
			summaries: [...this.summaries],
			addresses: [...this.addresses],
			addressChangeReasons: [...this.reasons],
			media: [...this.media]
		};
	}
}

export class ProfileSelection {
	mode = $state<ElementMode>('none');
	biography = $state(false);
	displayName = $state(false);
	withdrawDocument = $state(false);
	readonly elements = new SvelteMap<string, SelectedElement>();

	toTargets(): ProfileTargets {
		return {
			biography: this.biography,
			displayName: this.displayName,
			elements: resolveElements(this.mode, this.elements),
			withdrawDocument: this.withdrawDocument
		};
	}
}

export function toggleMember<Value>(
	set: { has(value: Value): boolean; add(value: Value): unknown; delete(value: Value): unknown },
	value: Value
): void {
	if (set.has(value)) set.delete(value);
	else set.add(value);
}

export function toggleElement(
	elements: Map<string, SelectedElement>,
	item: OutlineItem,
	version: string | null
): void {
	if (elements.delete(item.id)) return;
	for (const nestedId of listNestedIds(item)) elements.delete(nestedId);
	elements.set(item.id, {
		id: item.id,
		kind: item.kind,
		text: describeOutlineItem(item),
		version
	});
}
