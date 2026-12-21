// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { isDiscussionCursor, readLinkedCommentId } from './permalink.ts';

const ID = '01a28e00-0000-7000-8000-0000000000c1';

describe('readLinkedCommentId', () => {
	it('reads the comment of a permalink', () => {
		expect(readLinkedCommentId(`#comment-${ID}`)).toBe(ID);
		expect(readLinkedCommentId(`#comment-${ID.toUpperCase()}`)).toBe(ID);
	});

	it.each(['', '#', '#comment-', '#comment-1', `#other-${ID}`, `#comment-${ID}x`, ID])(
		'ignores %j',
		(hash) => {
			expect(readLinkedCommentId(hash)).toBeNull();
		}
	);
});

describe('isDiscussionCursor', () => {
	it('accepts a bounded cursor only', () => {
		expect(isDiscussionCursor(ID)).toBe(true);
		expect(isDiscussionCursor('')).toBe(false);
		expect(isDiscussionCursor('x'.repeat(257))).toBe(false);
	});
});
