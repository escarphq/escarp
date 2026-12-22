// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { page, userEvent } from 'vitest/browser';
import ArticleTabs from '#lib/features/articles/ArticleTabs.svelte';
import {
	closePage,
	openPage,
	query,
	signInTestAccount,
	signOutTestAccount
} from '#lib/testing/page-harness.ts';
import type { Comment, DiscussionPage, Thread } from './api.ts';
import DiscussionPageRoute from '../../../routes/articles/[[language=content_language]]/[slug]/discussion/+page.svelte';
import DiscussionView from './DiscussionView.svelte';

const ADDRESS = { language: 'en', slug: 'granite' };
const ACCOUNT_ID = '0198f2d0-0000-7000-8000-000000000030';
const OTHER_ID = '0198f2d0-0000-7000-8000-000000000031';
const ARTICLE_ID = '01a28e00-0000-7000-8000-000000000001';
const CSRF_TOKEN = 'csrf-token-value';
const ROOT_ID = '01a28e00-0000-7000-8000-0000000000a1';
const OWN_ID = '01a28e00-0000-7000-8000-0000000000a2';
const REPLY_ID = '01a28e00-0000-7000-8000-0000000000a3';
const NEW_ID = '01a28e00-0000-7000-8000-0000000000b1';
const LINKED_ID = '01a28e00-0000-7000-8000-0000000000e1';
const WIDE = 1280;
const NARROW = 320;
const EDITOR_TIMEOUT_MS = 20_000;
const TYPED = 'Please add a source';

type Route = (request: { path: string; body: Record<string, unknown> | null }) => Response;

let beforeNavigateHandler: ((navigation: Record<string, unknown>) => void) | undefined;

vi.mock('$app/env/public', () => ({
	RHEMON_TERMS_URL: undefined,
	RHEMON_PRIVACY_URL: undefined,
	RHEMON_LEGAL_NOTICE_URL: undefined,
	RHEMON_SOURCE_CODE_URL: undefined,
	RHEMON_STUDIO_ENABLED: true
}));
vi.mock('$app/state', () => import('#lib/testing/page-state.ts'));
vi.mock('$app/navigation', () => ({
	goto: vi.fn(() => Promise.resolve()),
	afterNavigate: () => {},
	beforeNavigate: (handler: (navigation: Record<string, unknown>) => void) => {
		beforeNavigateHandler = handler;
	},
	onNavigate: () => {}
}));

function comment(id: string, overrides: Partial<Comment> = {}): Comment {
	return {
		id,
		articleId: ARTICLE_ID,
		parentId: null,
		author: { id: OTHER_ID, username: 'grace' },
		body: [{ type: 'paragraph', content: [{ text: `Text ${id.slice(-2)}`, marks: [] }] }],
		unsupported: false,
		version: 1,
		createdAt: '2026-12-21T10:00:00Z',
		editedAt: null,
		deleted: null,
		...overrides
	};
}

function wireComment(source: Comment) {
	return {
		id: source.id,
		article_id: source.articleId,
		parent_id: source.parentId,
		author: source.author && { id: source.author.id, username: source.author.username },
		body: source.body?.map((block) =>
			block.type === 'paragraph'
				? {
						type: 'paragraph',
						content: block.content.map((run) => ({ type: 'text', text: run.text }))
					}
				: block
		),
		version: source.version,
		created_at: source.createdAt,
		edited_at: source.editedAt,
		deleted: source.deleted
	};
}

const OWN = comment(OWN_ID, { author: { id: ACCOUNT_ID, username: 'ada' } });
const REPLY = comment(REPLY_ID, { parentId: ROOT_ID });

function thread(root: Comment, replies: Comment[] = []): Thread {
	return { comment: root, replyCount: replies.length, replies, repliesNextCursor: null };
}

function openState(
	routes: Record<string, Route> = {},
	options: { signedIn?: boolean; permissions?: string[]; threads?: Thread[] } = {}
) {
	const {
		signedIn = true,
		permissions = [],
		threads = [thread(comment(ROOT_ID), [REPLY]), thread(OWN)]
	} = options;
	const calls: { method: string; path: string; body: Record<string, unknown> | null }[] = [];
	const send = vi.fn((path: string, init: RequestInit = {}) => {
		const method = init.method ?? 'GET';
		const body = init.body ? (JSON.parse(init.body as string) as Record<string, unknown>) : null;
		calls.push({ method, path, body });
		if (path === '/api/v1/account') {
			return Promise.resolve(
				signedIn
					? Response.json({
							account: {
								id: ACCOUNT_ID,
								username: 'ada',
								display_name: 'Ada',
								default_avatar_color: 5
							}
						})
					: Response.json({ error: { code: 'unauthenticated', message: '' } }, { status: 401 })
			);
		}
		if (path === '/api/v1/auth/session')
			return Promise.resolve(Response.json({ csrf_token: CSRF_TOKEN }));
		if (path === '/api/v1/account/permissions') {
			return Promise.resolve(Response.json({ roles: [], permissions }));
		}
		const route = routes[`${method} ${path}`];
		return Promise.resolve(route ? route({ path, body }) : Response.json({}, { status: 404 }));
	});
	vi.stubGlobal('fetch', send);
	const discussion: DiscussionPage = { articleId: ARTICLE_ID, threads, nextCursor: null };
	return {
		calls,
		props: {
			page: discussion,
			address: ADDRESS,
			reference: 'en:granite',
			origin: 'https://rhemon.example',
			isFirstPage: true
		}
	};
}

function writes(calls: ReturnType<typeof openState>['calls']) {
	return calls.filter(({ method }) => method !== 'GET');
}

async function open(
	width: number,
	routes?: Record<string, Route>,
	options?: Parameters<typeof openState>[1]
) {
	const state = openState(routes, options);
	await openPage(width, DiscussionView, state.props);
	return state;
}

async function waitForEditor() {
	await vi.waitFor(() => expect(document.querySelector('.ProseMirror')).not.toBeNull(), {
		timeout: EDITOR_TIMEOUT_MS
	});
}

async function writeText(text: string) {
	await waitForEditor();
	await userEvent.click(query('.ProseMirror'));
	await userEvent.keyboard(text);
}

function findButton(name: string): HTMLButtonElement {
	const button = Array.from(document.querySelectorAll('button')).find(
		(candidate) => candidate.textContent.trim() === name
	);
	if (!button) throw new Error(`${name} is missing`);
	return button;
}

const CREATED = (id = NEW_ID, extra: Partial<Comment> = {}) =>
	Response.json(
		wireComment(comment(id, { author: { id: ACCOUNT_ID, username: 'ada' }, ...extra })),
		{ status: 201 }
	);

beforeEach(() => {
	beforeNavigateHandler = undefined;
	signInTestAccount();
	history.replaceState(null, '', location.pathname);
});

afterEach(async () => {
	vi.restoreAllMocks();
	await closePage();
});

describe('signed out', () => {
	it('offers sign in with a return to the discussion and no writing', async () => {
		signOutTestAccount();
		await open(WIDE, {}, { signedIn: false });

		await vi.waitFor(() => expect(document.body.textContent).toContain('to write a comment.'));
		const link = Array.from(document.querySelectorAll<HTMLAnchorElement>('.discussion a')).find(
			(a) => a.textContent === 'Sign in'
		);
		const url = new URL(link?.href ?? '', location.href);
		expect(url.pathname).toBe('/login');
		expect(url.searchParams.get('return')).toBe('/articles/en/granite/discussion');
		expect(document.querySelector('.ProseMirror')).toBeNull();
		expect(document.querySelector('.discussion')?.textContent).not.toContain('Edit');
	});
});

describe('writing', () => {
	it('posts a new comment with a client id and shows it first', async () => {
		const { calls } = await open(WIDE, {
			'POST /api/v1/articles/en%3Agranite/discussion/comments': () => CREATED()
		});

		await vi.waitFor(() => findButton('Write a comment'));
		findButton('Write a comment').click();
		await writeText(TYPED);
		findButton('Post comment').click();

		await vi.waitFor(() => expect(query(`#comment-${NEW_ID}`)).toBeTruthy());
		const [post] = writes(calls);
		expect(post.body).toMatchObject({
			parent_id: null,
			body: [{ type: 'paragraph', content: [{ type: 'text', text: TYPED }] }]
		});
		expect(post.body?.id).toMatch(/^[0-9a-f]{8}-[0-9a-f]{4}-7/);
		expect(document.querySelector('article')?.id).toBe(`comment-${NEW_ID}`);
		expect(query('[role="status"]').textContent).toBe('Comment posted.');
		await vi.waitFor(() => expect(document.activeElement?.id).toBe(`comment-${NEW_ID}`));
	});

	it('formats with keyboard shortcuts and sends marks', async () => {
		const { calls } = await open(WIDE, {
			'POST /api/v1/articles/en%3Agranite/discussion/comments': () => CREATED()
		});

		await vi.waitFor(() => findButton('Write a comment'));
		findButton('Write a comment').click();
		await waitForEditor();
		await userEvent.click(query('.ProseMirror'));
		await userEvent.keyboard('{Control>}b{/Control}bold{Control>}b{/Control} plain');
		await userEvent.keyboard('{Control>}{Enter}{/Control}');

		await vi.waitFor(() => expect(writes(calls)).toHaveLength(1));
		expect(writes(calls)[0].body?.body).toEqual([
			{
				type: 'paragraph',
				content: [
					{ type: 'text', text: 'bold', marks: [{ type: 'strong' }] },
					{ type: 'text', text: ' plain' }
				]
			}
		]);
	});

	it('keeps the text and reuses the id when sending fails and is retried', async () => {
		let attempt = 0;
		const { calls } = await open(WIDE, {
			'POST /api/v1/articles/en%3Agranite/discussion/comments': () => {
				attempt += 1;
				return attempt === 1
					? Response.json({ error: { code: 'service_busy' } }, { status: 503 })
					: CREATED();
			}
		});

		await vi.waitFor(() => findButton('Write a comment'));
		findButton('Write a comment').click();
		await writeText(TYPED);
		findButton('Post comment').click();

		await vi.waitFor(() => expect(document.body.textContent).toContain('Your text was not sent'));
		expect(query('.ProseMirror').textContent).toBe(TYPED);
		findButton('Post comment').click();

		await vi.waitFor(() => expect(query(`#comment-${NEW_ID}`)).toBeTruthy());
		const [first, second] = writes(calls);
		expect(second.body?.id).toBe(first.body?.id);
	});

	it('uses a new id once the text has changed after a failure', async () => {
		const { calls } = await open(WIDE, {
			'POST /api/v1/articles/en%3Agranite/discussion/comments': () =>
				Response.json({ error: { code: 'service_busy' } }, { status: 503 })
		});

		await vi.waitFor(() => findButton('Write a comment'));
		findButton('Write a comment').click();
		await writeText(TYPED);
		findButton('Post comment').click();
		await vi.waitFor(() => expect(writes(calls)).toHaveLength(1));
		await userEvent.click(query('.ProseMirror'));
		await userEvent.keyboard('!');
		await vi.waitFor(() => expect(document.body.textContent).not.toContain('was not sent'));
		findButton('Post comment').click();

		await vi.waitFor(() => expect(writes(calls)).toHaveLength(2));
		expect(writes(calls)[1].body?.id).not.toBe(writes(calls)[0].body?.id);
	});

	it('posts a reply to a top-level comment', async () => {
		const { calls } = await open(WIDE, {
			'POST /api/v1/articles/en%3Agranite/discussion/comments': () =>
				CREATED(NEW_ID, { parentId: ROOT_ID })
		});

		await vi.waitFor(() => findButton('Reply'));
		findButton('Reply').click();
		await writeText('Agreed');
		findButton('Post reply').click();

		await vi.waitFor(() => expect(query(`#comment-${NEW_ID}`)).toBeTruthy());
		expect(writes(calls)[0].body?.parent_id).toBe(ROOT_ID);
	});

	it.each([
		[
			'a limit with its delay',
			429,
			{ error: { code: 'comment_limit_exceeded' } },
			'Try again in 5 minutes',
			'300'
		],
		[
			'a restriction with reason and end date',
			403,
			{
				error: {
					code: 'account_restricted',
					details: { reason: 'Personal attacks', expires_at: '2027-01-05T09:30:00Z' }
				}
			},
			'Personal attacks',
			null
		],
		[
			'a deleted parent',
			409,
			{ error: { code: 'parent_deleted' } },
			'The comment you are replying to was deleted',
			null
		],
		[
			'an ended session',
			401,
			{ error: { code: 'unauthenticated' } },
			'Sign in (opens in a new tab)',
			null
		]
	])('explains %s and keeps the text', async (_, status, body, expected, retryAfter) => {
		await open(WIDE, {
			'POST /api/v1/articles/en%3Agranite/discussion/comments': () =>
				Response.json(body, {
					status,
					headers: retryAfter ? { 'Retry-After': retryAfter } : undefined
				}),
			[`GET /api/v1/comments/${ROOT_ID}`]: () => Response.json(wireComment(comment(ROOT_ID)))
		});

		await vi.waitFor(() => findButton('Reply'));
		findButton('Reply').click();
		await writeText(TYPED);
		findButton('Post reply').click();

		await vi.waitFor(() => expect(query('[role="alert"]').textContent).toContain(expected));
		expect(query('.ProseMirror').textContent).toBe(TYPED);
	});

	it('rejects an empty comment without a request', async () => {
		const { calls } = await open(WIDE);

		await vi.waitFor(() => findButton('Write a comment'));
		findButton('Write a comment').click();
		await waitForEditor();
		findButton('Post comment').click();

		await vi.waitFor(() =>
			expect(query('[role="alert"]').textContent).toContain('Write something')
		);
		expect(writes(calls)).toHaveLength(0);
	});

	it('shows a counter near the limit and blocks sending beyond it', async () => {
		const { calls } = await open(WIDE);
		await vi.waitFor(() => findButton('Write a comment'));
		findButton('Write a comment').click();
		await waitForEditor();
		await userEvent.click(query('.ProseMirror'));
		const editor = query('.ProseMirror');

		document.execCommand('insertText', false, 'x'.repeat(5001));

		await vi.waitFor(() => expect(document.body.textContent).toContain('1 character too many'));
		findButton('Post comment').click();
		await vi.waitFor(() => expect(document.body.textContent).toContain('at most 5000 characters'));
		expect(writes(calls)).toHaveLength(0);
		expect(editor.isConnected).toBe(true);
	});
});

describe('own comments', () => {
	it('edits with the stored version and shows the new text', async () => {
		const { calls } = await open(WIDE, {
			[`PATCH /api/v1/comments/${OWN_ID}`]: ({ body }) =>
				Response.json({
					...wireComment({ ...OWN, version: 2, editedAt: '2026-12-21T12:00:00Z' }),
					body: body?.body
				})
		});

		await vi.waitFor(() => findButton('Edit'));
		findButton('Edit').click();
		await vi.waitFor(() => expect(query('.ProseMirror').textContent).toBe('Text a2'));
		await userEvent.keyboard('{Control>}{End}{/Control} more');
		findButton('Save changes').click();

		await vi.waitFor(() => expect(document.body.textContent).toContain('Edited'));
		expect(writes(calls)[0].body).toMatchObject({ version: 1 });
		expect(document.getElementById(`comment-${OWN_ID}`)?.textContent).toContain('Text a2 more');
	});

	it('shows the current version on a conflict, keeps the text and saves on top of it', async () => {
		let attempt = 0;
		const current = {
			...OWN,
			version: 3,
			body: [{ type: 'paragraph' as const, content: [{ text: 'Changed elsewhere', marks: [] }] }]
		};
		const { calls } = await open(WIDE, {
			[`PATCH /api/v1/comments/${OWN_ID}`]: () => {
				attempt += 1;
				return attempt === 1
					? Response.json(
							{ error: { code: 'comment_conflict', details: { current_version: 3 } } },
							{ status: 409 }
						)
					: Response.json(wireComment({ ...OWN, version: 4 }));
			},
			[`GET /api/v1/comments/${OWN_ID}`]: () => Response.json(wireComment(current))
		});

		await vi.waitFor(() => findButton('Edit'));
		findButton('Edit').click();
		await waitForEditor();
		await userEvent.click(query('.ProseMirror'));
		await userEvent.keyboard('{Control>}{End}{/Control} mine');
		findButton('Save changes').click();

		await vi.waitFor(() => expect(document.body.textContent).toContain('Current version'));
		expect(document.body.textContent).toContain('Changed elsewhere');
		expect(query('.ProseMirror').textContent).toBe('Text a2 mine');
		findButton('Save changes').click();

		await vi.waitFor(() => expect(writes(calls)).toHaveLength(2));
		expect(writes(calls)[1].body).toMatchObject({ version: 3 });
	});

	it('keeps its own version when the current version cannot be loaded', async () => {
		const { calls } = await open(WIDE, {
			[`PATCH /api/v1/comments/${OWN_ID}`]: () =>
				Response.json(
					{ error: { code: 'comment_conflict', details: { current_version: 3 } } },
					{ status: 409 }
				),
			[`GET /api/v1/comments/${OWN_ID}`]: () => new Response(null, { status: 503 })
		});

		await vi.waitFor(() => findButton('Edit'));
		findButton('Edit').click();
		await waitForEditor();
		await userEvent.click(query('.ProseMirror'));
		await userEvent.keyboard('{Control>}{End}{/Control} mine');
		findButton('Save changes').click();
		await vi.waitFor(() => expect(document.querySelector('[role="alert"]')).not.toBeNull());
		findButton('Save changes').click();

		await vi.waitFor(() => expect(writes(calls)).toHaveLength(2));
		expect(writes(calls)[1].body).toMatchObject({ version: 1 });
	});

	it('deletes only after confirmation and leaves a neutral note', async () => {
		const { calls } = await open(WIDE, {
			[`DELETE /api/v1/comments/${OWN_ID}`]: () => new Response(null, { status: 204 })
		});

		await vi.waitFor(() => findButton('Delete'));
		findButton('Delete').click();
		await vi.waitFor(() => expect(query('dialog[open]')).toBeTruthy());
		expect(writes(calls)).toHaveLength(0);
		await userEvent.keyboard('{Escape}');
		await vi.waitFor(() => expect(document.querySelector('dialog[open]')).toBeNull());
		expect(writes(calls)).toHaveLength(0);

		findButton('Delete').click();
		await vi.waitFor(() => expect(query('dialog[open]')).toBeTruthy());
		findButton('Delete comment').click();

		await vi.waitFor(() =>
			expect(document.getElementById(`comment-${OWN_ID}`)?.textContent).toContain('Comment deleted')
		);
		expect(writes(calls)).toHaveLength(1);
	});

	it('disappear from the list of topics when they are deleted', async () => {
		const { props } = openState({
			[`DELETE /api/v1/comments/${OWN_ID}`]: () => new Response(null, { status: 204 })
		});
		const article = { id: ARTICLE_ID, language: 'en', slug: 'granite', title: 'Granite' };
		await openPage(WIDE, DiscussionPageRoute, {
			data: { article, reference: 'en:granite', discussion: props.page, isFirstPage: true },
			params: { slug: 'granite' },
			form: null
		} as never);
		const listTopics = () =>
			[...query('nav[aria-label="Topics on this page"]').querySelectorAll('a')].map((link) =>
				link.textContent.trim()
			);
		expect(listTopics()).toEqual(['Text a1', 'Text a2']);

		await vi.waitFor(() => findButton('Delete'));
		findButton('Delete').click();
		await vi.waitFor(() => findButton('Delete comment'));
		findButton('Delete comment').click();

		await vi.waitFor(() => expect(listTopics()).toEqual(['Text a1', 'Comment deleted']));
	});

	it('offers no edit or delete on the comments of others', async () => {
		await open(WIDE, {}, { threads: [thread(comment(ROOT_ID))] });

		await vi.waitFor(() => findButton('Reply'));
		expect(
			Array.from(document.querySelectorAll('button')).map((b) => b.textContent.trim())
		).not.toContain('Edit');
	});
});

describe('moderation', () => {
	it('removes with an explicit erase choice and restores a kept comment', async () => {
		const removed = comment(ROOT_ID, { deleted: 'moderator', body: null, author: null });
		const { calls } = await open(
			WIDE,
			{
				[`POST /api/v1/comments/${ROOT_ID}/removal`]: () => Response.json(wireComment(removed)),
				[`DELETE /api/v1/comments/${ROOT_ID}/removal`]: () =>
					Response.json(wireComment(comment(ROOT_ID))),
				[`GET /api/v1/comments/${ROOT_ID}/moderation`]: () =>
					Response.json({
						body: [{ type: 'paragraph', content: [{ type: 'text', text: 'Secret' }] }]
					})
			},
			{ permissions: ['discussions.moderate'], threads: [thread(comment(ROOT_ID))] }
		);

		await vi.waitFor(() => findButton('Remove'));
		findButton('Remove').click();
		await vi.waitFor(() => expect(query('dialog[open]')).toBeTruthy());
		expect(findButton('Remove comment')).toBeTruthy();
		findButton('Remove comment').click();

		await vi.waitFor(() =>
			expect(document.getElementById(`comment-${ROOT_ID}`)?.textContent).toContain(
				'Comment removed by moderation'
			)
		);
		expect(writes(calls)[0].body).toEqual({ erase: false });

		findButton('Show removed text').click();
		await vi.waitFor(() => expect(document.body.textContent).toContain('Secret'));
		findButton('Restore').click();
		await vi.waitFor(() => expect(document.body.textContent).toContain('Text a1'));
		expect(writes(calls)[1].method).toBe('DELETE');
	});

	it('hides the removed text as soon as the moderator signs out', async () => {
		const removed = comment(ROOT_ID, { deleted: 'moderator', body: null, author: null });
		await open(
			WIDE,
			{
				'POST /api/v1/auth/logout': () => new Response(null, { status: 204 }),
				[`GET /api/v1/comments/${ROOT_ID}/moderation`]: () =>
					Response.json({
						body: [{ type: 'paragraph', content: [{ type: 'text', text: 'Secret' }] }]
					})
			},
			{ permissions: ['discussions.moderate'], threads: [thread(removed)] }
		);

		await vi.waitFor(() => findButton('Show removed text'));
		findButton('Show removed text').click();
		await vi.waitFor(() => expect(document.body.textContent).toContain('Secret'));
		await userEvent.click(query('.account-menu button'));
		await vi.waitFor(() => findButton('Sign out'));
		findButton('Sign out').click();

		await vi.waitFor(() => expect(document.body.textContent).not.toContain('Secret'));
	});

	it('sends erase only after choosing it', async () => {
		const { calls } = await open(
			WIDE,
			{
				[`POST /api/v1/comments/${ROOT_ID}/removal`]: () =>
					Response.json(
						wireComment(comment(ROOT_ID, { deleted: 'moderator', body: null, author: null }))
					)
			},
			{ permissions: ['discussions.moderate'], threads: [thread(comment(ROOT_ID))] }
		);

		await vi.waitFor(() => findButton('Remove'));
		findButton('Remove').click();
		await vi.waitFor(() => expect(query('dialog[open]')).toBeTruthy());
		await page.getByRole('radio', { name: /Remove and erase the text/ }).click();
		findButton('Remove and erase permanently').click();

		await vi.waitFor(() => expect(writes(calls)).toHaveLength(1));
		expect(writes(calls)[0].body).toEqual({ erase: true });
	});

	it('does not show moderation without the permission', async () => {
		await open(WIDE, {}, { threads: [thread(comment(ROOT_ID))] });

		await vi.waitFor(() => findButton('Reply'));
		expect(
			Array.from(document.querySelectorAll('button')).map((b) => b.textContent.trim())
		).not.toContain('Remove');
	});
});

describe('permalinks and reporting', () => {
	it('shows a linked comment that is not on the page', async () => {
		history.replaceState(null, '', `#comment-${LINKED_ID}`);

		await open(WIDE, {
			[`GET /api/v1/comments/${LINKED_ID}`]: () =>
				Response.json(
					wireComment(
						comment(LINKED_ID, {
							body: [{ type: 'paragraph', content: [{ text: 'From far away', marks: [] }] }]
						})
					)
				)
		});

		await vi.waitFor(() => expect(document.body.textContent).toContain('Linked comment'));
		expect(document.getElementById(`comment-${LINKED_ID}`)?.textContent).toContain('From far away');
	});

	it('says so when the linked comment is gone', async () => {
		history.replaceState(null, '', `#comment-${LINKED_ID}`);

		await open(WIDE, {
			[`GET /api/v1/comments/${LINKED_ID}`]: () =>
				Response.json({ error: { code: 'not_found' } }, { status: 404 })
		});

		await vi.waitFor(() =>
			expect(document.body.textContent).toContain('This comment no longer exists.')
		);
	});

	it('links every comment to the report form with the comment preselected', async () => {
		await open(WIDE);

		await vi.waitFor(() => findButton('Reply'));
		const link = document
			.getElementById(`comment-${ROOT_ID}`)
			?.querySelector<HTMLAnchorElement>('a[href*="/report"]');
		const url = new URL(link?.href ?? '');
		expect(url.searchParams.get('target')).toBe(`comment:${ROOT_ID}`);
	});
});

describe('unsent text', () => {
	it('warns before leaving and stays quiet after sending', async () => {
		await open(WIDE, {
			'POST /api/v1/articles/en%3Agranite/discussion/comments': () => CREATED()
		});
		await vi.waitFor(() => findButton('Write a comment'));
		findButton('Write a comment').click();
		await writeText(TYPED);
		const confirmation = vi.spyOn(window, 'confirm').mockReturnValue(false);
		const cancel = vi.fn();
		const leave = {
			type: 'link',
			shallow: false,
			to: { url: new URL('https://rhemon.example/other') },
			cancel
		};

		await vi.waitFor(() => expect(beforeNavigateHandler).toBeDefined());
		beforeNavigateHandler?.(leave);

		expect(confirmation).toHaveBeenCalledOnce();
		expect(cancel).toHaveBeenCalledOnce();

		findButton('Post comment').click();
		await vi.waitFor(() => expect(query(`#comment-${NEW_ID}`)).toBeTruthy());
		cancel.mockClear();
		beforeNavigateHandler?.(leave);
		expect(cancel).not.toHaveBeenCalled();
	});

	it('asks the browser to confirm when the page is closed', async () => {
		await open(WIDE);
		await vi.waitFor(() => findButton('Write a comment'));
		findButton('Write a comment').click();
		await writeText(TYPED);
		const cancel = vi.fn();

		beforeNavigateHandler?.({ type: 'leave', shallow: false, to: null, cancel });

		expect(cancel).toHaveBeenCalledOnce();
	});
});

describe('keyboard and narrow screens', () => {
	it('returns the focus to the reply action after cancelling', async () => {
		await open(WIDE);
		await vi.waitFor(() => findButton('Reply'));
		findButton('Reply').click();
		await waitForEditor();

		findButton('Cancel').click();

		await vi.waitFor(() => expect(document.activeElement).toBe(findButton('Reply')));
	});

	it('moves through the toolbar with arrow keys and keeps one tab stop', async () => {
		await open(WIDE);
		await vi.waitFor(() => findButton('Write a comment'));
		findButton('Write a comment').click();
		await vi.waitFor(() => expect(document.querySelector('[role="toolbar"]')).not.toBeNull());
		const buttons = Array.from(query('[role="toolbar"]').querySelectorAll('button'));

		buttons[0].focus();
		await userEvent.keyboard('{ArrowRight}');

		expect(document.activeElement).toBe(buttons[1]);
		expect(buttons.filter((button) => button.tabIndex === 0)).toEqual([buttons[1]]);
		await userEvent.keyboard('{End}');
		expect(document.activeElement).toBe(buttons.at(-1));
	});

	it('toggles a list with its shortcut and sends a list block', async () => {
		const { calls } = await open(WIDE, {
			'POST /api/v1/articles/en%3Agranite/discussion/comments': () => CREATED()
		});
		await vi.waitFor(() => findButton('Write a comment'));
		findButton('Write a comment').click();
		await waitForEditor();
		await userEvent.click(query('.ProseMirror'));
		await userEvent.keyboard('{Control>}{Shift>}8{/Shift}{/Control}one{Enter}two');
		findButton('Post comment').click();

		await vi.waitFor(() => expect(writes(calls)).toHaveLength(1));
		expect(writes(calls)[0].body?.body).toEqual([
			{
				type: 'list',
				ordered: false,
				items: [
					{ content: [{ type: 'text', text: 'one' }] },
					{ content: [{ type: 'text', text: 'two' }] }
				]
			}
		]);
	});

	it('does not overflow horizontally at 320 px with the editor, replies and a long word', async () => {
		const long = comment(ROOT_ID, {
			body: [{ type: 'paragraph', content: [{ text: 'w'.repeat(200), marks: [] }] }]
		});
		await open(NARROW, {}, { threads: [thread(long, [REPLY])] });

		await vi.waitFor(() => findButton('Reply'));
		findButton('Reply').click();
		await waitForEditor();

		expect(document.documentElement.scrollWidth).toBeLessThanOrEqual(NARROW);
	});

	it('fits the article tabs including Discussion at 320 px', async () => {
		signOutTestAccount();
		await openPage(NARROW, ArticleTabs, { address: ADDRESS, active: 'discussion' as const });

		const labels = Array.from(document.querySelectorAll('.tab-bar a')).map((a) =>
			a.textContent.trim()
		);
		expect(labels).toEqual(['Article', 'Discussion', 'History', 'Edit']);
		expect(query('.tab-bar a[aria-current="page"]').textContent.trim()).toBe('Discussion');
		expect(document.documentElement.scrollWidth).toBeLessThanOrEqual(NARROW);
	});
});
