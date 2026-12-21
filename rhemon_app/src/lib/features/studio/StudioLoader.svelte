<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { onMount } from 'svelte';
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { loadCurrentArticle } from '#lib/features/articles/api.ts';
	import { getAccountSession } from '#lib/features/auth/account-session.svelte.ts';
	import type { Account } from '#lib/features/auth/api.ts';
	import { resolveSignInPath } from '#lib/features/auth/return-path.ts';
	import { generateUuidV7 } from '#lib/features/documents/ids.ts';
	import { draftApi, type DraftMetadata, type DraftTarget } from '#lib/features/drafts/api.ts';
	import { ownProfileDocumentApi } from '#lib/features/profiles/own-document.ts';
	import { TabLease } from './drafts/document-lease.ts';
	import { localDrafts } from './drafts/local-drafts.ts';
	import { describeFailure } from './drafts/messages.ts';
	import { createNewDocument } from './drafts/new-document.ts';
	import {
		openDocument,
		type OpenResult,
		type OpenServices,
		type StudioTarget
	} from './drafts/open-document.ts';
	import { downloadDocument } from './session/download.ts';
	import Studio from './Studio.svelte';
	import StudioPage from './shell/StudioPage.svelte';
	import ActionButton from './ui/ActionButton.svelte';

	interface Props {
		target: StudioTarget;
	}

	interface OpenedDocument {
		result: OpenResult;
		services: OpenServices;
	}

	const PENDING_FILE_NAME = 'unsaved-changes';

	let { target }: Props = $props();

	const accountSession = getAccountSession();

	let opened = $state.raw<OpenedDocument | undefined>();
	let unmounted = false;
	let savedDraft: StudioTarget | undefined;

	async function reopen(takeOver?: boolean) {
		opened = undefined;
		let current = savedDraft ?? target;
		if (current.kind === 'article') {
			const article = await loadCurrentArticle(fetch, current.article.id);
			if (unmounted) return;
			if (article.ok) current = { kind: 'article', article: article.value };
		}
		await open(takeOver, current);
	}

	async function open(takeOver = false, documentTarget = savedDraft ?? target) {
		opened = undefined;
		const services: OpenServices = {
			api: draftApi,
			profileDocuments: ownProfileDocumentApi,
			local: localDrafts,
			lease: new TabLease(),
			writer: generateUuidV7(),
			createDocument: (type) => createNewDocument(generateUuidV7, type)
		};
		const result = await openDocument(documentTarget, services, takeOver);
		if (unmounted || result.kind !== 'ready') services.lease.release();
		if (unmounted) return;
		if (result.kind === 'belongs-to-article') {
			await goto(resolve('/studio/[article]', { article: result.articleId }), { replace: true });
			return;
		}
		if (result.kind === 'belongs-to-profile') {
			await goto(resolve('/studio/drafts/profile'), { replace: true });
			return;
		}
		if (result.kind === 'moved') {
			savedDraft = { kind: 'draft', draftId: result.draftId };
			showDraftAddress(result.draftId);
			await open(takeOver, savedDraft);
			return;
		}
		opened = { result, services };
	}

	function showDraftAddress(draftId: string) {
		void goto(resolve('/studio/drafts/[draft]', { draft: draftId }), {
			replace: true,
			shallow: true
		});
	}

	function followDraft(draftTarget: DraftTarget, draft: DraftMetadata) {
		if (draftTarget.kind === 'new') {
			savedDraft = { kind: 'draft', draftId: draft.id };
			showDraftAddress(draft.id);
		} else if (draftTarget.kind === 'article' && target.kind !== 'article') {
			void goto(resolve('/studio/[article]', { article: draftTarget.articleId }), {
				replace: true
			});
		}
	}

	onMount(() => {
		void open();
		return () => {
			unmounted = true;
		};
	});
</script>

{#if !opened}
	<StudioPage>
		<p role="status">Opening…</p>
	</StudioPage>
{:else if opened.result.kind === 'ready'}
	<Studio
		opening={opened.result.opening}
		services={opened.services}
		onBound={followDraft}
		onSignedIn={(account: Account) => accountSession.signedIn(account)}
		reopen={(takeOver?: boolean) => void reopen(takeOver)}
	/>
{:else}
	{@const { result } = opened}
	<StudioPage>
		{#if result.kind === 'elsewhere'}
			<h1>This draft is open in another tab</h1>
			<p>
				Only one tab can edit a draft, so that tabs do not overwrite each other. If you continue
				here, the other tab saves its changes and stops editing.
			</p>
			<div class="actions">
				<ActionButton primary onclick={() => void open(true)}>Edit here</ActionButton>
			</div>
		{:else if result.kind === 'signed-out'}
			<h1>Sign in to use Studio</h1>
			<p>
				Studio saves your work as private drafts of your account. After you sign in, you return
				here.
			</p>
			<div class="actions">
				<!-- eslint-disable-next-line svelte/no-navigation-without-resolve -->
				<a href={resolveSignInPath(`${page.url.pathname}${page.url.search}`)}>Sign in</a>
			</div>
		{:else if result.kind === 'unsupported'}
			{@const { pending } = result}
			<h1>This draft cannot be opened here</h1>
			<p>
				It uses a document format that this version of Rhemon does not support. The draft was not
				changed, and Studio does not save over it.
			</p>
			{#if pending}
				<p>This browser also holds unsaved changes to it.</p>
				<div class="actions">
					<ActionButton onclick={() => downloadDocument(pending, PENDING_FILE_NAME)}>
						Download unsaved changes
					</ActionButton>
				</div>
			{/if}
		{:else if result.kind === 'missing'}
			<h1>Draft not found</h1>
			<p>The draft was deleted or belongs to a different account.</p>
		{:else if result.kind === 'failed'}
			<h1>The document could not be opened</h1>
			<p>{describeFailure(result.failure)} Changes stored in this browser are not affected.</p>
			<div class="actions">
				<ActionButton primary onclick={() => void open()}>Try again</ActionButton>
			</div>
		{/if}
		<p><a href={resolve('/studio')}>Go to your drafts</a></p>
	</StudioPage>
{/if}

<style>
	.actions {
		display: flex;
		align-items: center;
		gap: var(--studio-gap-5);
	}
</style>
