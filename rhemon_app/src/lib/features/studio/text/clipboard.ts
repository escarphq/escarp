// SPDX-License-Identifier: AGPL-3.0-only

import { DOMSerializer, type Schema } from 'prosemirror-model';
import { IDENTITY_ATTRIBUTE } from './schema.ts';

class IdentifyingClipboardSerializer extends DOMSerializer {
	readonly #readIdentities: () => readonly string[];

	constructor(schema: Schema, readIdentities: () => readonly string[]) {
		super(DOMSerializer.nodesFromSchema(schema), DOMSerializer.marksFromSchema(schema));
		this.#readIdentities = readIdentities;
	}

	serializeFragment(
		...parameters: Parameters<DOMSerializer['serializeFragment']>
	): ReturnType<DOMSerializer['serializeFragment']> {
		const fragment = super.serializeFragment(...parameters);
		const identities = this.#readIdentities().join(' ');
		for (const citation of fragment.querySelectorAll('[data-studio-citation]')) {
			citation.setAttribute(IDENTITY_ATTRIBUTE, identities);
		}
		return fragment;
	}
}

export function createClipboardSerializer(
	schema: Schema,
	readIdentities: () => readonly string[]
): DOMSerializer {
	return new IdentifyingClipboardSerializer(schema, readIdentities);
}
