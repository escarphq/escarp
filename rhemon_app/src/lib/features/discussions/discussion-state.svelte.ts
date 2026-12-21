// SPDX-License-Identifier: AGPL-3.0-only

import { createContext } from 'svelte';
import { SvelteSet } from 'svelte/reactivity';
import type { ArticleAddress } from '#lib/features/articles/address.ts';
import type { Comment, ReplyPage, Thread } from './api.ts';

export interface DiscussionOptions {
	threads: Thread[];
	address: ArticleAddress;
	reference: string;
	origin: string;
	isFirstPage: boolean;
}

function byAge(first: Comment, second: Comment): number {
	return (
		Date.parse(first.createdAt) - Date.parse(second.createdAt) || first.id.localeCompare(second.id)
	);
}

export class DiscussionState {
	threads = $state<Thread[]>([]);
	linked = $state<Comment | null>(null);
	targetId = $state<string | null>(null);
	announcement = $state('');
	readonly address: ArticleAddress;
	readonly reference: string;
	readonly origin: string;
	readonly isFirstPage: boolean;
	readonly #unsent = new SvelteSet<string>();

	constructor(options: DiscussionOptions) {
		this.threads = structuredClone(options.threads);
		this.address = options.address;
		this.reference = options.reference;
		this.origin = options.origin;
		this.isFirstPage = options.isFirstPage;
	}

	get hasUnsentText(): boolean {
		return this.#unsent.size > 0;
	}

	setUnsent(key: string, unsent: boolean): void {
		if (unsent) this.#unsent.add(key);
		else this.#unsent.delete(key);
	}

	replace(comment: Comment): void {
		if (this.linked?.id === comment.id) this.linked = comment;
		for (const thread of this.threads) {
			if (thread.comment.id === comment.id) thread.comment = comment;
			const index = thread.replies.findIndex((reply) => reply.id === comment.id);
			if (index >= 0) thread.replies[index] = comment;
		}
	}

	addTopLevel(comment: Comment): void {
		if (this.isFirstPage && !this.threads.some((thread) => thread.comment.id === comment.id)) {
			this.threads.unshift({ comment, replyCount: 0, replies: [], repliesNextCursor: null });
		}
	}

	addReply(comment: Comment): void {
		const thread = this.threads.find((entry) => entry.comment.id === comment.parentId);
		if (!thread || thread.replies.some((reply) => reply.id === comment.id)) return;
		thread.replies.push(comment);
		thread.replies.sort(byAge);
		thread.replyCount += 1;
	}

	appendReplies(parentId: string, page: ReplyPage): void {
		const thread = this.threads.find((entry) => entry.comment.id === parentId);
		if (!thread) return;
		const known = thread.replies.map((reply) => reply.id);
		thread.replies.push(...page.replies.filter((reply) => !known.includes(reply.id)));
		thread.replies.sort(byAge);
		thread.repliesNextCursor = page.nextCursor;
	}
}

export const [getDiscussion, setDiscussion] = createContext<DiscussionState>();
