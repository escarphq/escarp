<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import type { ApiFailure } from '#lib/api/client.ts';
	import Notice from '#lib/components/ui/Notice.svelte';
	import StatusMessage from '#lib/features/account-settings/StatusMessage.svelte';
	import { getAccountSession } from '#lib/features/auth/account-session.svelte.ts';
	import { loadCsrfToken } from '#lib/features/auth/api.ts';
	import { focusElement } from '#lib/features/auth/focus.ts';
	import FormAlert from '#lib/features/auth/FormAlert.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { createArticleReference } from './address.ts';
	import type { ArticleHeading, ArticleVersion } from './api.ts';
	import LanguageVersionRow from './LanguageVersionRow.svelte';
	import type { LinkCandidate } from './link-candidates.ts';
	import LinkArticleForm from './LinkArticleForm.svelte';
	import { displayArticleTitle } from './title.ts';
	import { describeTranslationFailure } from './translation-failures.ts';
	import { linkArticleVersion, unlinkArticleVersion } from './translation-group.ts';
	import { loadArticleTranslations, type ArticleTranslations } from './translations.ts';

	interface Props {
		article: ArticleHeading;
		translations: ArticleTranslations;
	}

	let { article, translations }: Props = $props();

	const session = getAccountSession();

	type WriteOutcome = { ok: true } | { ok: false; failure: ApiFailure };

	let current = $derived(translations);
	let busy = $state(false);
	let status = $state<string | null>(null);
	let failure = $state<string | null>(null);
	let list = $state<HTMLElement>();

	const ownVersion = $derived(
		current.versions.find(
			({ language, slug }) => language === article.language && slug === article.slug
		)
	);
	const articleKey = $derived(ownVersion?.articleId ?? createArticleReference(article));
	const hasLanguage = $derived(article.language !== '');
	const canEdit = $derived(session.status === 'signed-in' && hasLanguage);

	async function reloadList(): Promise<void> {
		const reloaded = await loadArticleTranslations(fetch, articleKey, 'no-cache');
		if (reloaded.ok) current = reloaded.value;
	}

	async function write(
		announcement: string,
		send: (csrfToken: string) => Promise<WriteOutcome>
	): Promise<boolean> {
		if (busy) return false;
		busy = true;
		status = null;
		failure = null;
		const token = await loadCsrfToken();
		const result = token.ok ? await send(token.token) : token;
		if (result.ok) {
			status = announcement;
		} else {
			const described = describeTranslationFailure(result.failure);
			failure = described.message;
			if (described.listIsStale) await reloadList();
		}
		busy = false;
		return result.ok;
	}

	async function linkCandidate(candidate: LinkCandidate): Promise<boolean> {
		const linked = await write(
			m.language_versions_linked({ article: displayArticleTitle(candidate.title) }),
			async (csrfToken) => {
				const result = await linkArticleVersion(csrfToken, articleKey, candidate.id);
				if (result.ok) current = result.translations;
				return result;
			}
		);
		if (linked) await focusElement(() => list);
		return linked;
	}

	async function unlinkVersion(version: ArticleVersion): Promise<boolean> {
		const { groupId } = current;
		if (groupId === null) return false;
		const removed = await write(
			m.language_versions_unlinked({ article: displayArticleTitle(version.title) }),
			async (csrfToken) => {
				const result = await unlinkArticleVersion(csrfToken, version.articleId, groupId);
				if (!result.ok) return result;
				current = {
					...current,
					versions: current.versions.filter(({ articleId }) => articleId !== version.articleId)
				};
				await reloadList();
				return result;
			}
		);
		if (removed) await focusElement(() => list);
		return removed;
	}
</script>

<div class="versions">
	<ol bind:this={list} tabindex="-1">
		{#each current.versions as version (version.articleId)}
			<li>
				<LanguageVersionRow
					{version}
					isCurrent={version.articleId === ownVersion?.articleId}
					{canEdit}
					{busy}
					onunlink={unlinkVersion}
				/>
			</li>
		{/each}
	</ol>
	{#if current.versions.length <= 1}
		<p class="note">{m.language_versions_only()}</p>
	{/if}
	<StatusMessage message={status} />
	{#if failure}
		<FormAlert title={m.language_versions_failed()} message={failure} />
	{/if}
	{#if !hasLanguage}
		<Notice title={m.language_versions_needs_language()} />
	{:else if session.status === 'signed-out'}
		<Notice title={m.language_versions_signed_out()}>
			<a href={resolve('/login')}>{m.account_sign_in()}</a>
		</Notice>
	{:else if session.status === 'unknown'}
		<p class="note" role="status">{m.language_versions_checking()}</p>
	{:else}
		<LinkArticleForm versions={current.versions} {busy} onlink={linkCandidate} />
	{/if}
</div>

<style>
	.versions {
		display: grid;
		gap: var(--space-5);
		min-inline-size: 0;
	}

	ol {
		margin: 0;
		padding: 0;
		list-style: none;
		border-block-start: var(--border-width-thin) solid var(--color-rule);
	}

	li {
		padding-block: var(--space-1);
	}

	li + li {
		border-block-start: var(--border-width-thin) solid var(--color-border);
	}

	.note {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}
</style>
