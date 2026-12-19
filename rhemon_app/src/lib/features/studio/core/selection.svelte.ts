// SPDX-License-Identifier: AGPL-3.0-only

import type { NodeId } from '#lib/features/documents/types.ts';

export class Selection {
	ids = $state.raw<readonly NodeId[]>([]);

	has(id: NodeId): boolean {
		return this.ids.includes(id);
	}

	replace(ids: readonly NodeId[]) {
		this.ids = ids.filter((id, index) => ids.indexOf(id) === index);
	}

	add(ids: readonly NodeId[]) {
		this.replace([...this.ids, ...ids]);
	}

	toggle(id: NodeId) {
		this.ids = this.has(id)
			? this.ids.filter((selectedId) => selectedId !== id)
			: [...this.ids, id];
	}

	clear() {
		if (this.ids.length > 0) this.ids = [];
	}
}
