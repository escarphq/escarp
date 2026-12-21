// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { isEditorPath, isStudioPath, toEditPath } from './studio-route.ts';

describe('isEditorPath', () => {
	it.each(['/studio', '/studio/x', '/edit', '/edit/', '/edit/drafts/new', '/%65dit/x'])(
		'covers %s',
		(pathname) => {
			expect(isEditorPath(pathname)).toBe(true);
		}
	);

	it.each(['/', '/editor', '/edited/x', '/articles/edit', '/edit%2Fx'])(
		'leaves %s alone',
		(pathname) => {
			expect(isEditorPath(pathname)).toBe(false);
		}
	);

	it('keeps both editors apart', () => {
		expect(isStudioPath('/edit/x')).toBe(false);
	});
});

describe('toEditPath', () => {
	it('names the same document in the other editor', () => {
		expect(toEditPath('/studio/drafts/new?id=1&source=2')).toBe('/edit/drafts/new?id=1&source=2');
	});
});
