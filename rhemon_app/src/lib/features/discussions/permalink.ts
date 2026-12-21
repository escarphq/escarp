// SPDX-License-Identifier: AGPL-3.0-only

const LINKED_COMMENT = /^#comment-([0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12})$/i;

export function readLinkedCommentId(hash: string): string | null {
	return LINKED_COMMENT.exec(hash)?.[1].toLowerCase() ?? null;
}

const MAX_CURSOR_LENGTH = 256;

export function isDiscussionCursor(value: string): boolean {
	return value.length > 0 && value.length <= MAX_CURSOR_LENGTH;
}
