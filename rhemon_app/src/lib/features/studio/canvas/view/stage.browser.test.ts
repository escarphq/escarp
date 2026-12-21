// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { ArticleDocument } from '#lib/features/documents/types.ts';
import { closePage, openPage, query, signInTestAccount } from '#lib/testing/page-harness.ts';
import type { ArtboardTheme } from '../../session/studio-session.svelte.ts';
import { StudioFormulas } from '../../formulas/studio-formulas.svelte.ts';
import { CanvasEditor } from '../canvas-editor.svelte.ts';
import Stage from './Stage.svelte';

const ROOT = '0198f2d0-0000-7000-8000-000000000001';
const HEADING = '0198f2d0-0000-7000-8000-000000000002';
const WINDOW_WIDTH = 1280;
const THEME: ArtboardTheme = 'light';

const DOCUMENT: ArticleDocument = {
	schema: 1,
	root: ROOT,
	nodes: {
		[ROOT]: { type: 'article', children: [HEADING] },
		[HEADING]: {
			type: 'heading',
			content: [
				{
					type: 'text',
					text: 'Linked heading',
					marks: [{ type: 'link', href: 'https://rhemon.example/' }]
				}
			]
		}
	},
	sources: {}
};

vi.mock('$app/state', () => import('#lib/testing/page-state.ts'));

async function openStage(readerPreview: boolean): Promise<void> {
	const editor = new CanvasEditor(DOCUMENT);
	editor.readerPreview = readerPreview;
	await openPage(WINDOW_WIDTH, Stage, {
		editor,
		resolveMedia: () => undefined,
		describeMediaProblem: () => undefined,
		formulas: new StudioFormulas(),
		theme: THEME,
		language: 'en',
		profile: undefined
	});
}

function readLinkPointerEvents(): string {
	return getComputedStyle(query('.stage .canvas a')).pointerEvents;
}

beforeEach(signInTestAccount);

afterEach(closePage);

describe('stage', () => {
	it('keeps links inert while editing', async () => {
		await openStage(false);

		expect(readLinkPointerEvents()).toBe('none');
	});

	it('offers links in the reader preview', async () => {
		await openStage(true);

		expect(readLinkPointerEvents()).toBe('auto');
	});
});
