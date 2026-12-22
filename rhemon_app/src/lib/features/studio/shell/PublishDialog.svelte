<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import { onMount, tick, untrack } from 'svelte';
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import type { ApiFailure } from '#lib/api/client.ts';
	import {
		createArticleReference,
		resolveArticlePath,
		resolveRevisionPath
	} from '#lib/features/articles/address.ts';
	import { refreshArticleResponses, type PublishedArticle } from '#lib/features/articles/api.ts';
	import { displayArticleTitle } from '#lib/features/articles/title.ts';
	import LicenceConsentField from '#lib/features/articles/LicenceConsentField.svelte';
	import {
		loadLicenceConsent,
		type LicenceConsentVariant
	} from '#lib/features/articles/licence.ts';
	import {
		DEFAULT_TEXT_KIND,
		listTextKindOptions,
		type TextKind
	} from '#lib/features/articles/text-kind.ts';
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
	const MAX_SUMMARY_LENGTH = 500;
	const CONSENT_TIMEOUT_MS = 10_000;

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
	let consentChecked = $state(false);
	let consentError = $state<string>();
	let consentInput = $state<HTMLInputElement>();

	const blockers = $derived(
		listPublishBlockers(editor.document, editor.tree.order, (id) => media.store.find(id))
	);
	const isNew = $derived(sync.target.kind === 'new');
	const consent = $derived(view.kind === 'unconfirmed' ? null : sync.licenceConsent);
	const consentVariant = $derived<LicenceConsentVariant>(
		sync.target.kind === 'profile'
			? 'profile'
			: sync.target.kind === 'new' && sync.target.translationSource
				? 'translation'
				: 'article'
	);

	const addressHint = $derived(
		session.language === undefined || session.language === UNDETERMINED_LANGUAGE
			? m.studio_publish_address_hint_language()
			: slug.trim() === ''
				? m.studio_publish_address_hint_slug()
				: m.studio_publish_address_hint_url({
						url: describeArticleUrl(session.language, slug.trim())
					})
	);

	const initialView = untrack(() => view);

	const publicationNoteId = `${formId}-publication-note`;
	const publicationNote = $derived.by(() => {
		if (!profile) {
			return isNew ? m.studio_publish_note_new_article() : m.studio_publish_note_revision();
		}
		return profile.published
			? m.studio_publish_note_replace_profile()
			: m.studio_publish_note_new_profile();
	});

	onMount(() => {
		void media.refreshDocument();
		void loadArticleConsent();
	});

	$effect(() => {
		if (consentChecked) consentError = undefined;
	});

	async function loadArticleConsent() {
		const { articleId } = session;
		if (articleId === undefined || sync.licenceConsent !== null) return;
		const result = await loadLicenceConsent(articleId, AbortSignal.timeout(CONSENT_TIMEOUT_MS));
		if (result.ok) sync.learnLicenceConsent(result.value);
	}

	function focusInvalidField() {
		void tick().then(() => dialog?.querySelector<HTMLElement>('[aria-invalid="true"]')?.focus());
	}

	function revealBlockers() {
		void tick().then(() => dialog?.querySelector('[data-blockers]')?.scrollIntoView());
	}

	function requireConsent() {
		consentChecked = false;
		consentError = m.licence_consent_error();
		void tick().then(() => consentInput?.focus());
	}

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
				sync.target.language === UNDETERMINED_LANGUAGE
					? m.studio_failure_language_required()
					: undefined;
			if (slugError !== undefined || languageError !== undefined) {
				focusInvalidField();
				return;
			}
			sync.setSlug(slug);
		}
		if (consent?.required && !consentChecked) {
			requireConsent();
			return;
		}
		busy = true;
		await media.refreshDocument();
		if (blockers.length > 0) {
			busy = false;
			view = { kind: 'form' };
			revealBlockers();
			return;
		}
		session.publishing = true;
		const outcome = await sync
			.publish(summary.trim(), consent?.required && consentChecked ? consent.licence : undefined)
			.finally(() => {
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
			case 'licenceRequired':
				view = { kind: 'form' };
				requireConsent();
				return;
			case 'unsaved':
				showSaveProblem();
				return;
			case 'failed':
				if (SLUG_CODES.some((code) => hasCode(outcome.failure, code))) {
					slugError = describeFailure(outcome.failure);
					view = { kind: 'form' };
					focusInvalidField();
					return;
				}
				if (hasCode(outcome.failure, 'language_required')) {
					languageError = m.studio_failure_language_required();
					view = { kind: 'form' };
					focusInvalidField();
					return;
				}
				if (showExistingTranslation(outcome.failure)) return;
				view = blockers.length > 0 ? { kind: 'form' } : describeRejected(outcome.failure);
				if (blockers.length > 0) revealBlockers();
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
			view = { kind: 'failed', message: m.studio_publish_save_failed() };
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
		// eslint-disable-next-line svelte/no-navigation-without-resolve
		void goto(session.routes.article(article.id), { refreshAll: true });
	}

	async function viewArticle(article: PublishedArticle) {
		busy = true;
		await refreshArticleResponses(fetch, createArticleReference(article));
		await goto(resolveArticlePath(article), { invalidateAll: true });
	}
</script>

<Dialog
	bind:element={dialog}
	title={view.kind === 'published' ? m.studio_status_published_label() : m.studio_command_publish()}
	locked={busy}
	fixedActions
	onclose={close}
>
	{#if view.kind === 'published'}
		{#if view.publication.kind === 'article'}
			<p role="status" tabindex="-1" data-result>
				{m.studio_publish_article_published({
					title: displayArticleTitle(view.publication.article.title)
				})}
			</p>
		{:else if view.publication.profile.visibility === 'public'}
			<p role="status" tabindex="-1" data-result>
				{m.studio_publish_profile_published()}
			</p>
		{:else}
			<p role="status" tabindex="-1" data-result>
				{m.studio_publish_profile_made_private()}
			</p>
		{/if}
	{:else}
		{#if view.kind === 'problems'}
			<div role="alert" class="notice" tabindex="-1" data-result>
				<p>{m.studio_publish_problems_intro()}</p>
				<ul>
					{#each view.problems as problem, index (index)}
						{@const { nodeId } = problem}
						<li>
							<span>{problem.message}</span>
							{#if nodeId !== undefined}
								<ActionButton onclick={() => show(nodeId)}>{m.studio_action_show()}</ActionButton>
							{/if}
						</li>
					{/each}
				</ul>
			</div>
		{:else if view.kind === 'outdated'}
			<div role="alert" class="notice" tabindex="-1" data-result>
				{#if profile}
					<p>
						{m.studio_publish_outdated_profile()}
					</p>
					<p>
						{m.studio_publish_outdated_profile_replace()}
					</p>
				{:else}
					<p>
						{m.studio_publish_outdated_article()}
					</p>
					<p>
						<a
							href={resolveRevisionPath({ slug: session.articleId ?? '' }, view.headRevisionId)}
							target="_blank"
						>
							{m.studio_publish_outdated_read_revision()}
						</a>
						{m.studio_publish_outdated_article_replace()}
					</p>
				{/if}
			</div>
		{:else if view.kind === 'translated'}
			<div role="alert" class="notice" tabindex="-1" data-result>
				<p>
					{m.studio_publish_translated_before()}
					<a href={resolveArticlePath({ slug: view.articleId })} target="_blank">
						{describeLanguage(view.language)}
					</a>{m.studio_publish_translated_after()}
				</p>
				<p>
					{m.studio_publish_translated_hint()}
				</p>
			</div>
		{:else if view.kind === 'unconfirmed'}
			<p role="alert" class="notice" tabindex="-1" data-result>
				{profile ? m.studio_publish_unconfirmed_page() : m.studio_publish_unconfirmed_article()}
			</p>
		{:else if view.kind === 'failed'}
			<p role="alert" class="notice" tabindex="-1" data-result>
				{m.studio_publish_failed({ message: view.message })}
			</p>
		{/if}
		{#if blockers.length > 0}
			<div role="status" class="notice" data-blockers>
				<p>{m.studio_publish_images_blocked()}</p>
				<ul>
					{#each blockers as blocker (blocker.mediaId)}
						<li>
							<span>{blocker.message}</span>
							<span class="item-actions">
								<ActionButton disabled={busy} onclick={() => show(blocker.nodeId)}>
									{m.studio_action_show()}
								</ActionButton>
								{#if blocker.releasable}
									<ActionButton
										disabled={busy}
										onclick={() =>
											(session.mediaDialog = { kind: 'release', mediaId: blocker.mediaId })}
									>
										{m.studio_action_release()}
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
				{m.studio_publish_images_uploading()}
			</p>
		{/if}
		<form
			id={formId}
			onsubmit={(event) => {
				event.preventDefault();
				void publish();
			}}
		>
			<div class="subject">
				<p class="title" lang={session.language}>
					{session.title.text.trim() || m.studio_untitled()}
				</p>
				<p id={publicationNoteId}>{publicationNote}</p>
			</div>
			{#if isNew}
				<DialogField
					label={m.studio_publish_field_address()}
					autofocus
					hint={addressHint}
					error={slugError}
					disabled={busy || view.kind === 'unconfirmed'}
					oninput={() => (slugError = undefined)}
					bind:value={slug}
				/>
				{#if session.language !== undefined}
					<SelectField
						label={m.studio_publish_field_language()}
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
				<SelectField
					label={m.studio_publish_field_text_kind()}
					options={listTextKindOptions()}
					value={sync.target.kind === 'new'
						? (sync.target.textKind ?? DEFAULT_TEXT_KIND)
						: DEFAULT_TEXT_KIND}
					disabled={busy || view.kind === 'unconfirmed'}
					onchange={(textKind: TextKind) => sync.setTextKind(textKind)}
				/>
			{/if}
			{#if !profile}
				<DialogField
					label={m.studio_publish_field_summary()}
					autofocus={!isNew}
					placeholder={isNew
						? m.studio_publish_placeholder_new()
						: m.studio_publish_placeholder_change()}
					hint={m.studio_publish_summary_hint()}
					maxlength={MAX_SUMMARY_LENGTH}
					disabled={busy || view.kind === 'unconfirmed'}
					bind:value={summary}
				/>
			{/if}
			{#if consent?.required}
				<LicenceConsentField
					state={consent}
					variant={consentVariant}
					bind:checked={consentChecked}
					bind:input={consentInput}
					error={consentError}
				/>
			{/if}
		</form>
	{/if}

	{#snippet actions()}
		{#if view.kind === 'published'}
			{@const { publication } = view}
			<ActionButton disabled={busy} onclick={() => dialog?.close()}>
				{m.studio_publish_continue_editing()}
			</ActionButton>
			{#if publication.kind === 'article'}
				<ActionButton primary disabled={busy} onclick={() => void viewArticle(publication.article)}>
					{m.studio_publish_view_article()}
				</ActionButton>
			{:else if profile}
				<ActionButton
					primary
					disabled={busy}
					onclick={() => void goto(resolve('/@[username]', { username: profile.account.username }))}
				>
					{m.studio_publish_view_profile()}
				</ActionButton>
			{/if}
		{:else}
			<ActionButton disabled={busy} onclick={() => dialog?.close()}>
				{m.studio_action_cancel()}
			</ActionButton>
			{#if view.kind === 'outdated'}
				{@const { headRevisionId } = view}
				<ActionButton primary disabled={busy} onclick={() => void replaceRevision(headRevisionId)}>
					{m.studio_publish_replace()}
				</ActionButton>
			{:else}
				<ActionButton
					type="submit"
					form={formId}
					primary
					disabled={busy}
					aria-describedby={publicationNoteId}
				>
					{busy
						? m.studio_publish_publishing()
						: view.kind === 'form'
							? m.studio_command_publish()
							: m.studio_action_try_again()}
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

	.subject {
		display: grid;
		gap: var(--studio-gap-1);
	}

	.title {
		font-weight: var(--font-weight-semibold);
		overflow-wrap: anywhere;
	}

	.notice a {
		color: var(--studio-accent-text);
	}

	ul {
		display: grid;
		gap: var(--studio-gap-3);
		margin: 0;
		padding: 0;
		list-style: none;
	}

	.item-actions {
		display: flex;
		flex: none;
		gap: var(--studio-gap-3);
	}

	li {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: var(--studio-gap-2) var(--studio-gap-4);
	}

	li > span:first-child {
		flex: 1 1 10rem;
		overflow-wrap: anywhere;
	}
</style>
