<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { onMount, tick, untrack } from 'svelte';
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import type { ApiFailure } from '#lib/api/client.ts';
	import {
		createArticleReference,
		resolveArticlePath,
		resolveRevisionPath
	} from '#lib/features/articles/address.ts';
	import { loadCurrentArticle, type PublishedArticle } from '#lib/features/articles/api.ts';
	import type { Publication } from '#lib/features/drafts/api.ts';
	import { UNDETERMINED_LANGUAGE } from '#lib/features/documents/content-languages.ts';
	import { hasCode, readDetail } from '../drafts/failures.ts';
	import {
		describeDiagnostics,
		describeFailure,
		describeRejection,
		type DocumentProblem
	} from '../drafts/messages.ts';
	import { describeLanguage, listLanguageOptions } from '../drafts/languages.ts';
	import { findSlugProblem, suggestSlug } from '../drafts/slug.ts';
	import { listPublishBlockers } from '../media/publish-blockers.ts';
	import { describeArticleUrl } from '#lib/features/articles/article-reference.ts';
	import { getStudioSession } from '../session/studio-session.svelte.ts';
	import ActionButton from '../ui/ActionButton.svelte';
	import Dialog from '../ui/Dialog.svelte';
	import DialogField from '../ui/DialogField.svelte';
	import SelectField from '../ui/SelectField.svelte';
	import { showNode } from './show-node.ts';

	type View =
		| { kind: 'form' }
		| { kind: 'problems'; problems: readonly DocumentProblem[] }
		| { kind: 'outdated'; headRevisionId: string }
		| { kind: 'translated'; language: string; articleId: string }
		| { kind: 'unconfirmed' }
		| { kind: 'failed'; message: string }
		| { kind: 'published'; publication: Publication };

	const SLUG_CODES = ['slug_taken', 'slug_required', 'invalid_slug'];
	const LANGUAGE_REQUIRED = 'Choose the language the article is written in.';
	const MAX_SUMMARY_LENGTH = 500;

	const session = getStudioSession();
	const { editor, media, profile, sync } = session;
	const formId = $props.id();

	let dialog: HTMLDialogElement | undefined = $state();
	let view = $state.raw<View>({
		kind: sync.unconfirmedSummary === undefined ? 'form' : 'unconfirmed'
	});
	let slug = $state(
		(sync.target.kind === 'new' ? sync.target.slug : null) ?? suggestSlug(session.title.text)
	);
	let slugError = $state<string | undefined>();
	let languageError = $state<string | undefined>();
	let summary = $state(sync.unconfirmedSummary ?? '');
	let busy = $state(false);

	const blockers = $derived(
		listPublishBlockers(editor.document, editor.tree.order, (id) => media.store.find(id))
	);
	const isNew = $derived(sync.target.kind === 'new');

	const addressHint = $derived(
		session.language === undefined || session.language === UNDETERMINED_LANGUAGE
			? 'The full address also contains the language.'
			: slug.trim() === ''
				? 'Use lowercase letters, digits and single hyphens.'
				: `The article appears at ${describeArticleUrl(session.language, slug.trim())}`
	);

	const initialView = untrack(() => view);

	const publicationNoteId = `${formId}-publication-note`;
	const publicationNote = $derived.by(() => {
		if (!profile) {
			return isNew
				? 'Publishing makes this article public immediately. Everyone can read it.'
				: 'Publishing makes your changes public immediately. Everyone can read them.';
		}
		return profile.published
			? 'Publishing makes this page public immediately and replaces the current version, which is not kept.'
			: 'Publishing makes your profile page public immediately. Everyone can see it.';
	});

	onMount(() => void media.refreshDocument());

	$effect(() => {
		if (view === initialView || view.kind === 'form') return;
		void tick().then(() => dialog?.querySelector<HTMLElement>('[data-result]')?.focus());
	});

	function describeRejected(failure: ApiFailure): View {
		const problem = describeRejection(session.readCurrentDocument(), failure);
		return problem
			? { kind: 'problems', problems: [problem] }
			: { kind: 'failed', message: describeFailure(failure) };
	}

	async function publish() {
		if (busy) return;
		if (sync.target.kind === 'new') {
			slug = slug.trim();
			slugError = findSlugProblem(slug);
			languageError =
				sync.target.language === UNDETERMINED_LANGUAGE ? LANGUAGE_REQUIRED : undefined;
			if (slugError !== undefined || languageError !== undefined) return;
			sync.setSlug(slug);
		}
		busy = true;
		await media.refreshDocument();
		if (blockers.length > 0) {
			busy = false;
			view = { kind: 'form' };
			return;
		}
		session.publishing = true;
		const outcome = await sync.publish(summary.trim()).finally(() => {
			session.publishing = false;
		});
		if (outcome.kind === 'published') session.finished = true;
		if (outcome.kind === 'failed') await media.refreshDocument();
		busy = false;
		switch (outcome.kind) {
			case 'incomplete':
				view = {
					kind: 'problems',
					problems: describeDiagnostics(session.document, sync.diagnostics)
				};
				return;
			case 'unsaved':
				showSaveProblem();
				return;
			case 'failed':
				if (SLUG_CODES.some((code) => hasCode(outcome.failure, code))) {
					slugError = describeFailure(outcome.failure);
					view = { kind: 'form' };
					return;
				}
				if (hasCode(outcome.failure, 'language_required')) {
					languageError = LANGUAGE_REQUIRED;
					view = { kind: 'form' };
					return;
				}
				if (showExistingTranslation(outcome.failure)) return;
				view = blockers.length > 0 ? { kind: 'form' } : describeRejected(outcome.failure);
				return;
			default:
				view = outcome;
		}
	}

	function showExistingTranslation(failure: ApiFailure): boolean {
		const articleId = readDetail(failure, 'article_id');
		const { language } = session;
		if (!hasCode(failure, 'translation_exists') || articleId === undefined) return false;
		if (language === undefined) return false;
		languageError = describeFailure(failure);
		view = { kind: 'translated', language, articleId };
		return true;
	}

	function showSaveProblem() {
		const { status } = sync;
		if (status.kind === 'paused') {
			dialog?.close();
			session.draftDecisionOpen = true;
		} else if (status.kind === 'troubled') {
			view = describeRejected(status.trouble.failure);
		} else {
			view = { kind: 'failed', message: 'The draft could not be saved before publishing.' };
		}
	}

	async function replaceRevision(headRevisionId: string) {
		sync.moveToRevision(headRevisionId);
		await publish();
	}

	function show(nodeId: string) {
		dialog?.close();
		void showNode(session, nodeId);
	}

	function close() {
		session.publishOpen = false;
		if (view.kind !== 'published') return;
		if (view.publication.kind === 'article') continueEditing(view.publication.article);
		else session.reopen();
	}

	function continueEditing(article: PublishedArticle) {
		void goto(resolve('/studio/[article]', { article: article.id }), { refreshAll: true });
	}

	async function viewArticle(article: PublishedArticle) {
		busy = true;
		await loadCurrentArticle(fetch, createArticleReference(article));
		await goto(resolveArticlePath(article));
	}
</script>

<Dialog
	bind:element={dialog}
	title={view.kind === 'published' ? 'Published' : 'Publish'}
	locked={busy}
	onclose={close}
>
	{#if view.kind === 'published'}
		{#if view.publication.kind === 'article'}
			<p role="status" tabindex="-1" data-result>
				“{view.publication.article.title}” is published. Everyone can read it now, and the revision
				history shows your changes.
			</p>
		{:else if view.publication.profile.visibility === 'public'}
			<p role="status" tabindex="-1" data-result>
				Your profile page is published. Everyone can see it now.
			</p>
		{:else}
			<p role="status" tabindex="-1" data-result>
				Your profile page was published and has been made private since.
			</p>
		{/if}
	{:else}
		{#if view.kind === 'problems'}
			<div role="alert" class="notice" tabindex="-1" data-result>
				<p>The draft is kept, but it cannot be published yet:</p>
				<ul>
					{#each view.problems as problem, index (index)}
						{@const { nodeId } = problem}
						<li>
							<span>{problem.message}</span>
							{#if nodeId !== undefined}
								<ActionButton onclick={() => show(nodeId)}>Show</ActionButton>
							{/if}
						</li>
					{/each}
				</ul>
			</div>
		{:else if view.kind === 'outdated'}
			<div role="alert" class="notice" tabindex="-1" data-result>
				{#if profile}
					<p>
						Your profile page was published again after you started this draft. Nothing was
						published now and your draft is unchanged.
					</p>
					<p>
						If you replace it, the other version is lost, because earlier versions of a profile page
						are not kept.
					</p>
				{:else}
					<p>
						The article was changed after you started this draft. Nothing was published and your
						draft is unchanged.
					</p>
					<p>
						<a
							href={resolveRevisionPath({ slug: session.articleId ?? '' }, view.headRevisionId)}
							target="_blank"
						>
							Read the current revision
						</a>
						and add what is missing to your draft. If you replace it, your version becomes the article
						and the other changes remain in the revision history only.
					</p>
				{/if}
			</div>
		{:else if view.kind === 'translated'}
			<div role="alert" class="notice" tabindex="-1" data-result>
				<p>
					The article already exists in
					<a href={resolveArticlePath({ slug: view.articleId })} target="_blank">
						{describeLanguage(view.language)}
					</a>. Nothing was published and your draft is unchanged.
				</p>
				<p>
					Add what is missing to the existing version, or choose another language for your draft.
				</p>
			</div>
		{:else if view.kind === 'unconfirmed'}
			<p role="alert" class="notice" tabindex="-1" data-result>
				The connection was interrupted, so it is unclear whether the {profile ? 'page' : 'article'} was
				published. Try again to find out. It is not published twice.
			</p>
		{:else if view.kind === 'failed'}
			<p role="alert" class="notice" tabindex="-1" data-result>
				Nothing was published. {view.message}
			</p>
		{/if}
		{#if blockers.length > 0}
			<div role="status" class="notice">
				<p>Some images cannot be published yet:</p>
				<ul>
					{#each blockers as blocker (blocker.mediaId)}
						<li>
							<span>{blocker.message}</span>
							<span class="item-actions">
								<ActionButton disabled={busy} onclick={() => show(blocker.nodeId)}>
									Show
								</ActionButton>
								{#if blocker.releasable}
									<ActionButton
										disabled={busy}
										onclick={() =>
											(session.mediaDialog = { kind: 'release', mediaId: blocker.mediaId })}
									>
										Release…
									</ActionButton>
								{/if}
							</span>
						</li>
					{/each}
				</ul>
			</div>
		{/if}
		{#if session.canvasUploads.pending.length > 0}
			<p role="status" class="notice">
				Images that are still being uploaded are not part of the document yet.
			</p>
		{/if}
		<form
			id={formId}
			onsubmit={(event) => {
				event.preventDefault();
				void publish();
			}}
		>
			{#if isNew}
				<DialogField
					label="Address"
					autofocus
					hint={addressHint}
					error={slugError}
					disabled={busy || view.kind === 'unconfirmed'}
					oninput={() => (slugError = undefined)}
					bind:value={slug}
				/>
				{#if session.language !== undefined}
					<SelectField
						label="Language"
						options={listLanguageOptions(session.language)}
						value={session.language}
						disabled={busy || view.kind === 'unconfirmed'}
						error={languageError}
						onchange={(language: string) => {
							languageError = undefined;
							if (view.kind === 'translated') view = { kind: 'form' };
							sync.setLanguage(language);
						}}
					/>
				{/if}
			{/if}
			{#if !profile}
				<DialogField
					label="Summary of your changes"
					autofocus={!isNew}
					placeholder={isNew ? 'Create the article' : 'What did you change?'}
					hint="Optional. Shown in the public revision history."
					maxlength={MAX_SUMMARY_LENGTH}
					disabled={busy || view.kind === 'unconfirmed'}
					bind:value={summary}
				/>
			{/if}
			<p id={publicationNoteId} class="publication-note">{publicationNote}</p>
		</form>
	{/if}

	{#snippet actions()}
		{#if view.kind === 'published'}
			{@const { publication } = view}
			<ActionButton disabled={busy} onclick={() => dialog?.close()}>Continue editing</ActionButton>
			{#if publication.kind === 'article'}
				<ActionButton primary disabled={busy} onclick={() => void viewArticle(publication.article)}>
					View article
				</ActionButton>
			{:else if profile}
				<ActionButton
					primary
					disabled={busy}
					onclick={() => void goto(resolve('/@[username]', { username: profile.account.username }))}
				>
					View profile
				</ActionButton>
			{/if}
		{:else}
			<ActionButton disabled={busy} onclick={() => dialog?.close()}>Cancel</ActionButton>
			{#if view.kind === 'outdated'}
				{@const { headRevisionId } = view}
				<ActionButton primary disabled={busy} onclick={() => void replaceRevision(headRevisionId)}>
					Replace with my version
				</ActionButton>
			{:else}
				<ActionButton
					type="submit"
					form={formId}
					primary
					disabled={busy}
					aria-describedby={publicationNoteId}
				>
					{busy ? 'Publishing…' : view.kind === 'form' ? 'Publish' : 'Try again'}
				</ActionButton>
			{/if}
		{/if}
	{/snippet}
</Dialog>

<style>
	form {
		display: grid;
		gap: var(--studio-gap-5);
	}

	.notice {
		display: grid;
		gap: var(--studio-gap-3);
		padding: var(--studio-gap-4) var(--studio-gap-5);
		border-inline-start: var(--studio-indicator-width) solid var(--studio-warning);
		background-color: var(--studio-raised);
	}

	.publication-note {
		color: var(--studio-text-muted);
	}

	.notice a {
		color: var(--studio-accent-text);
	}

	ul {
		display: grid;
		gap: var(--studio-gap-3);
		max-block-size: 14rem;
		margin: 0;
		padding: 0;
		overflow-y: auto;
		list-style: none;
	}

	.item-actions {
		display: flex;
		flex: none;
		gap: var(--studio-gap-3);
	}

	li {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: var(--studio-gap-4);
	}
</style>
