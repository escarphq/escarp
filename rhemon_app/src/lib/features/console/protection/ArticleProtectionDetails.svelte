<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { onMount, tick } from 'svelte';
	import { resolve } from '$app/paths';
	import type { ApiFailure } from '#lib/api/client.ts';
	import Button from '#lib/components/ui/Button.svelte';
	import LoadFailure from '#lib/features/account-settings/LoadFailure.svelte';
	import { formatZonedDateTime } from '#lib/features/account-settings/format.ts';
	import StatusMessage from '#lib/features/account-settings/StatusMessage.svelte';
	import { resolveArticlePath } from '#lib/features/articles/address.ts';
	import { displayArticleTitle } from '#lib/features/articles/title.ts';
	import { m } from '#lib/paraglide/messages.js';
	import ConsolePanel from '../ConsolePanel.svelte';
	import { CursorList } from '../cursor-list.svelte.ts';
	import CursorListView from '../CursorListView.svelte';
	import type { ModerationNotice } from '../notice/notice.ts';
	import NoticeForm from '../notice/NoticeForm.svelte';
	import PanelSection from '../PanelSection.svelte';
	import {
		loadArticleProtection,
		loadProtectionHistory,
		protectArticle,
		type ArticleProtection,
		type ProtectionEntry
	} from './api.ts';
	import { describeProtectionFailure, isNotFound } from './failures.ts';
	import LiftProtectionDialog from './LiftProtectionDialog.svelte';
	import ProtectionEntryView from './ProtectionEntryView.svelte';

	interface Props {
		article: string;
	}

	let { article }: Props = $props();

	const history = new CursorList<ProtectionEntry>((cursor) =>
		loadProtectionHistory(article, cursor)
	);

	let current = $state.raw<ArticleProtection | null>(null);
	let loadFailure = $state.raw<ApiFailure | null>(null);
	let heading = $state<HTMLHeadingElement>();
	let editing = $state(false);
	let lifting = $state(false);
	let announcement = $state<string | null>(null);

	const protection = $derived(current?.protection ?? null);
	const initialNotice = $derived(
		protection
			? {
					reason: protection.reason,
					expiresAt: protection.expiresAt,
					internalNote: history.items?.find(({ id }) => id === protection.id)?.internalNote ?? null
				}
			: undefined
	);
	const formLabel = $derived(
		protection ? m.console_protection_change() : m.console_protection_start()
	);

	onMount(() => void load());

	async function load() {
		loadFailure = null;
		const [loaded] = await Promise.all([loadArticleProtection(article), history.reload()]);
		if (loaded.ok) current = loaded.value;
		else loadFailure = loaded.failure;
	}

	async function refresh(message: string) {
		announcement = message;
		await load();
		await tick();
		heading?.focus();
	}

	async function save(notice: ModerationNotice): Promise<ApiFailure | null> {
		announcement = null;
		const message = protection ? m.console_protection_changed() : m.console_protection_saved();
		const result = await protectArticle(article, notice);
		if (!result.ok) return result.failure;
		editing = false;
		await refresh(message);
		return null;
	}
</script>

<ConsolePanel
	title={current ? displayArticleTitle(current.article.title) : m.console_protection_title()}
>
	<p class="links">
		<a href={resolve('/console/protection')}>{m.console_protection_back()}</a>
		{#if current && current.article.slug !== null}
			<a
				href={resolveArticlePath({
					language: current.article.language,
					slug: current.article.slug
				})}
			>
				{m.console_protection_view_article()}
			</a>
		{/if}
	</p>
	{#if loadFailure}
		{#if isNotFound(loadFailure)}
			<p class="note" role="status">{m.console_protection_not_found()}</p>
		{:else}
			<LoadFailure
				title={m.console_protection_load_failed()}
				message={describeProtectionFailure(loadFailure)}
				onretry={() => void load()}
			/>
		{/if}
	{:else if current === null}
		<p class="note" role="status">{m.console_list_loading()}</p>
	{/if}
	{#if current}
		<PanelSection
			title={m.console_protection_state_title()}
			description={m.console_protection_explanation()}
			bind:heading
		>
			<StatusMessage message={announcement} />
			<p class="state">
				{#if protection?.expiresAt}
					{m.console_protection_state_until({ date: formatZonedDateTime(protection.expiresAt) })}
				{:else if protection}
					{m.console_protection_state_unlimited()}
				{:else}
					{m.console_protection_state_none()}
				{/if}
			</p>
			{#if editing}
				<NoticeForm
					label={formLabel}
					visibleLegend={m.console_protection_visible_legend()}
					visibleHint={m.console_protection_visible_hint()}
					submitLabel={formLabel}
					failureTitle={m.console_protection_failed()}
					initial={initialNotice}
					{save}
					describeFailure={describeProtectionFailure}
					oncancel={() => {
						editing = false;
						heading?.focus();
					}}
				/>
			{:else}
				<div class="actions">
					<Button
						disabled={protection !== null && history.items === null}
						onclick={() => (editing = true)}
					>
						{formLabel}
					</Button>
					{#if protection}
						<Button onclick={() => (lifting = true)}>{m.console_protection_lift()}</Button>
					{/if}
				</div>
			{/if}
		</PanelSection>
		<PanelSection title={m.console_protection_history()}>
			<CursorListView
				list={history}
				label={m.console_protection_history()}
				failureTitle={m.console_protection_list_failed()}
				empty={m.console_protection_none_for_article()}
			>
				{#snippet entry(past: ProtectionEntry)}
					<ProtectionEntryView protection={past} />
				{/snippet}
			</CursorListView>
		</PanelSection>
	{/if}
</ConsolePanel>

{#if lifting}
	<LiftProtectionDialog
		articleId={article}
		onlifted={() => {
			lifting = false;
			editing = false;
			void refresh(m.console_protection_lifted());
		}}
		onclose={() => (lifting = false)}
	/>
{/if}

<style>
	.links {
		display: flex;
		flex-wrap: wrap;
		gap: var(--space-2) var(--space-5);
		font-size: var(--font-size-sm);
	}

	.note {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	.state {
		font-weight: var(--font-weight-medium);
	}

	.actions {
		display: flex;
		flex-wrap: wrap;
		gap: var(--space-2);
	}
</style>
