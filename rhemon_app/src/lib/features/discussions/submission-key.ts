// SPDX-License-Identifier: AGPL-3.0-only

import { generateUuidV7 } from '#lib/features/documents/ids.ts';

export class SubmissionKey {
	#id: string | null = null;
	#content: string | null = null;

	issue(content: string): string {
		if (this.#id === null || this.#content !== content) {
			this.#id = generateUuidV7();
			this.#content = content;
		}
		return this.#id;
	}

	reset(): void {
		this.#id = null;
		this.#content = null;
	}
}
