<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import { onMount, untrack } from 'svelte';
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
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
	import { refreshTarget } from './drafts/refresh-target.ts';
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
	let currentTarget = untrack(() => target);
	let redactionReloaded = $state(false);

	function createServices(): OpenServices {
		return {
			api: draftApi,
			profileDocuments: ownProfileDocumentApi,
			local: localDrafts,
			lease: new TabLease(),
			writer: generateUuidV7(),
			createDocument: (type) => createNewDocument(generateUuidV7, type)
		};
	}

	async function reopen(takeOver = false) {
		opened = undefined;
		const refreshed = await refreshTarget(fetch, savedDraft ?? currentTarget);
		if (unmounted) return;
		if (refreshed.ok) {
			currentTarget = refreshed.value;
		} else if (redactionReloaded) {
			const result: OpenResult =
				refreshed.failure === 'not-found'
					? { kind: 'missing' }
					: { kind: 'failed', failure: { kind: 'unreachable' } };
			opened = { result, services: createServices() };
			return;
		}
		await open(takeOver);
	}

	function reopenAfterDecision(takeOver?: boolean) {
		redactionReloaded = false;
		void reopen(takeOver);
	}

	function reloadAfterRedaction() {
		redactionReloaded = true;
		void reopen();
	}

	async function open(takeOver = false) {
		opened = undefined;
		const services = createServices();
		const result = await openDocument(savedDraft ?? currentTarget, services, takeOver);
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
			await open(takeOver);
			return;
		}
		if (result.kind === 'signed-out') void accountSession.refresh();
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
		<p role="status">{m.studio_loader_opening()}</p>
	</StudioPage>
{:else if opened.result.kind === 'ready'}
	<Studio
		opening={opened.result.opening}
		services={opened.services}
		onBound={followDraft}
		onSignedIn={(account: Account) => accountSession.signedIn(account)}
		reopen={reopenAfterDecision}
		{reloadAfterRedaction}
		{redactionReloaded}
	/>
{:else}
	{@const { result } = opened}
	<StudioPage>
		{#if result.kind === 'elsewhere'}
			<h1>{m.studio_loader_elsewhere_title()}</h1>
			<p>
				{m.studio_loader_elsewhere_text()}
			</p>
			<div class="actions">
				<ActionButton primary onclick={() => void open(true)}>
					{m.studio_decision_edit_here()}
				</ActionButton>
			</div>
		{:else if result.kind === 'signed-out'}
			<h1>{m.studio_loader_sign_in_title()}</h1>
			<p>
				{m.studio_loader_sign_in_text()}
			</p>
			<div class="actions">
				<!-- eslint-disable-next-line svelte/no-navigation-without-resolve -->
				<a href={resolveSignInPath(`${page.url.pathname}${page.url.search}`)}>
					{m.studio_action_sign_in()}
				</a>
				<ActionButton onclick={() => void open()}>{m.studio_action_try_again()}</ActionButton>
			</div>
		{:else if result.kind === 'unsupported'}
			{@const { pending } = result}
			<h1>{m.studio_loader_unsupported_title()}</h1>
			<p>
				{m.studio_loader_unsupported_text()}
			</p>
			{#if pending}
				<p>{m.studio_loader_pending()}</p>
				<div class="actions">
					<ActionButton onclick={() => downloadDocument(pending, PENDING_FILE_NAME)}>
						{m.studio_loader_download_pending()}
					</ActionButton>
				</div>
			{/if}
		{:else if result.kind === 'missing'}
			<h1>{m.studio_loader_missing_title()}</h1>
			<p>{m.studio_loader_missing_text()}</p>
		{:else if result.kind === 'failed'}
			<h1>{m.studio_loader_failed_title()}</h1>
			<p>{m.studio_loader_failed_text({ message: describeFailure(result.failure) })}</p>
			<div class="actions">
				<ActionButton primary onclick={() => void reopen()}>
					{m.studio_action_try_again()}
				</ActionButton>
			</div>
		{/if}
		<p><a href={resolve('/studio')}>{m.studio_loader_go_to_drafts()}</a></p>
	</StudioPage>
{/if}

<style>
	.actions {
		display: flex;
		align-items: center;
		gap: var(--studio-gap-5);
	}
</style>
