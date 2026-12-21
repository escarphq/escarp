// SPDX-License-Identifier: AGPL-3.0-only

import type { StyleGroup } from '#lib/features/documents/node-style.ts';
import type { NodeId } from '#lib/features/documents/types.ts';
import type { CanvasEditor } from '../canvas/canvas-editor.svelte.ts';
import { changeStyleGroup, clearStyleGroups, type StyleChange } from './style-edit.ts';

export interface StyleWriter {
	preview<Group extends StyleGroup>(group: Group, change: StyleChange<Group>): void;
	commit<Group extends StyleGroup>(group: Group, change: StyleChange<Group>, field?: string): void;
	clear(groups: readonly StyleGroup[]): void;
	cancel(): void;
}

export function createStyleWriter(
	{ store }: CanvasEditor,
	readIds: () => readonly NodeId[]
): StyleWriter {
	const build = <Group extends StyleGroup>(group: Group, change: StyleChange<Group>) =>
		changeStyleGroup(store.committedDocument, readIds(), group, change);
	return {
		preview: (group, change) => void store.preview(build(group, change)),
		commit: (group, change, field) => {
			const coalesceKey = field && `style-${group}-${field}-${readIds().join(',')}`;
			store.commit(build(group, change), { coalesceKey });
		},
		clear: (groups) =>
			void store.commit(clearStyleGroups(store.committedDocument, readIds(), groups)),
		cancel: () => store.cancelPreview()
	};
}
