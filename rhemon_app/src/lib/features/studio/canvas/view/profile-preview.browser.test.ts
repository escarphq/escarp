// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { ArticleDocument, Breakpoint } from '#lib/features/documents/types.ts';
import type { PublicProfile } from '#lib/features/profiles/api.ts';
import {
	ACCOUNT_NAME,
	closePage,
	openPage,
	query,
	signInTestAccount
} from '#lib/testing/page-harness.ts';
import ProfilePage from '../../../../../routes/@[username]/+page.svelte';
import type { ArtboardTheme } from '../../session/studio-session.svelte.ts';
import { StudioFormulas } from '../../formulas/studio-formulas.svelte.ts';
import { CanvasEditor } from '../canvas-editor.svelte.ts';
import Stage from './Stage.svelte';

const ROOT = '0198f2d0-0000-7000-8000-000000000001';
const HEADING = '0198f2d0-0000-7000-8000-000000000002';
const STUDIO_WINDOW_WIDTH = 1600;
const THEME: ArtboardTheme = 'light';

const DEVICES: { breakpoint: Breakpoint; width: number }[] = [
	{ breakpoint: 'compact', width: 375 },
	{ breakpoint: 'medium', width: 800 },
	{ breakpoint: 'wide', width: 1280 }
];

const PROFILE: PublicProfile = {
	username: ACCOUNT_NAME,
	displayName: 'Ada',
	biography: 'Collects shapes.',
	avatar: null,
	defaultAvatarColor: 0,
	registeredAt: '2026-12-01T12:00:00Z',
	badges: []
};

const DOCUMENT: ArticleDocument = {
	schema: 1,
	root: ROOT,
	nodes: {
		[ROOT]: { type: 'profile', children: [HEADING] },
		[HEADING]: { type: 'heading', content: [{ type: 'text', text: 'Shapes' }] }
	},
	sources: {}
};

vi.mock('$app/state', () => import('#lib/testing/page-state.ts'));

function readHeaderArrangement() {
	const header = getComputedStyle(query('.profile-header'));
	const avatar = query('.profile-header .avatar').getBoundingClientRect();
	const about = query('.profile-header .about').getBoundingClientRect();
	return {
		columnGap: header.columnGap,
		columns: header.gridTemplateColumns.split(' ').length,
		nameSize: getComputedStyle(query('.profile-header .name')).fontSize,
		aboutStartsBelowAvatar: about.left === avatar.left
	};
}

async function openPublicProfile(width: number): Promise<void> {
	await openPage(width, ProfilePage, {
		params: { username: ACCOUNT_NAME },
		data: {
			profile: PROFILE,
			content: { status: 'published', document: DOCUMENT, language: 'en', licence: null },
			media: {},
			formulas: new Map()
		}
	});
}

async function openStudioPreview(breakpoint: Breakpoint): Promise<void> {
	const editor = new CanvasEditor(DOCUMENT);
	editor.breakpoint = breakpoint;
	editor.readerPreview = true;
	await openPage(STUDIO_WINDOW_WIDTH, Stage, {
		editor,
		resolveMedia: () => undefined,
		describeMediaProblem: () => undefined,
		formulas: new StudioFormulas(),
		theme: THEME,
		language: 'en',
		profile: PROFILE
	});
}

beforeEach(signInTestAccount);

afterEach(closePage);

describe.each(DEVICES)('profile preview at $width pixels', ({ breakpoint, width }) => {
	it('arranges the header like the public page', async () => {
		await openPublicProfile(width);
		const published = readHeaderArrangement();
		await closePage();
		signInTestAccount();
		await openStudioPreview(breakpoint);
		expect(query('.stage').offsetWidth).toBe(width);
		expect(readHeaderArrangement()).toEqual(published);
	});
});
