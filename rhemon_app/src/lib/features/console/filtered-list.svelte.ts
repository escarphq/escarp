// SPDX-License-Identifier: AGPL-3.0-only

import type { ApiOutcome } from '#lib/api/client.ts';
import { CursorList, type CursorPage } from './cursor-list.svelte.ts';

export type FilteredPageLoader<Item, Filter> = (
	filter: Filter,
	cursor: string | null
) => Promise<ApiOutcome<CursorPage<Item>>>;

export class FilteredList<Item, Filter extends object> {
	filter: Filter;
	readonly list: CursorList<Item>;
	readonly #initial: Filter;

	constructor(initial: Filter, loadPage: FilteredPageLoader<Item, Filter>) {
		this.#initial = initial;
		this.filter = $state.raw(initial);
		this.list = new CursorList<Item>((cursor) => loadPage(this.filter, cursor));
	}

	get filtered(): boolean {
		const keys = Object.keys(this.#initial) as (keyof Filter)[];
		return keys.some((key) => this.filter[key] !== this.#initial[key]);
	}

	apply(changes: Partial<Filter>): void {
		this.filter = { ...this.filter, ...changes };
		this.list.clear();
		void this.list.reload();
	}
}
