<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { onMount, tick } from 'svelte';
	import type { ApiFailure } from '#lib/api/client.ts';
	import Button from '#lib/components/ui/Button.svelte';
	import Notice from '#lib/components/ui/Notice.svelte';
	import StatusMessage from '#lib/features/account-settings/StatusMessage.svelte';
	import { getAccountSession } from '#lib/features/auth/account-session.svelte.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { CursorList } from '../cursor-list.svelte.ts';
	import CursorListView from '../CursorListView.svelte';
	import type { Identity } from '../identities/api.ts';
	import type { ModerationNotice } from '../notice/notice.ts';
	import NoticeForm from '../notice/NoticeForm.svelte';
	import PanelSection from '../PanelSection.svelte';
	import {
		ACTIVE_RESTRICTION,
		loadIdentityRestrictions,
		restrictIdentity,
		type Restriction
	} from './api.ts';
	import { describeRestrictionFailure } from './failures.ts';
	import LiftRestrictionDialog from './LiftRestrictionDialog.svelte';
	import RestrictionEntry from './RestrictionEntry.svelte';

	interface Props {
		identity: Identity;
		onchange: () => void;
	}

	let { identity, onchange }: Props = $props();

	const session = getAccountSession();
	const history = new CursorList<Restriction>((cursor) =>
		loadIdentityRestrictions(identity.id, cursor)
	);

	let heading = $state<HTMLHeadingElement>();
	let editing = $state(false);
	let lifting = $state.raw<Restriction | null>(null);
	let announcement = $state<string | null>(null);

	const active = $derived(history.items?.find(({ state }) => state === ACTIVE_RESTRICTION));
	const isOwnAccount = $derived(session.account?.id === identity.id);

	onMount(() => void history.reload());

	async function refresh(message: string) {
		announcement = message;
		onchange();
		await history.reload();
		await tick();
		heading?.focus();
	}

	async function restrict(notice: ModerationNotice): Promise<ApiFailure | null> {
		announcement = null;
		const result = await restrictIdentity(identity.id, notice);
		if (!result.ok) {
			if (describeRestrictionFailure(result.failure).stale) {
				onchange();
				void history.reload();
			}
			return result.failure;
		}
		editing = false;
		await refresh(m.console_restriction_saved({ username: identity.username }));
		return null;
	}

	function finishLifting() {
		lifting = null;
		void refresh(m.console_restriction_lifted({ username: identity.username }));
	}
</script>

<PanelSection
	title={m.console_restriction_title()}
	description={m.console_restriction_explanation()}
	bind:heading
>
	<StatusMessage message={announcement} />
	{#if active}
		<div class="current">
			<p>{m.console_restriction_change_hint()}</p>
			<Button onclick={() => (lifting = active)}>{m.console_restriction_lift()}</Button>
		</div>
	{:else if isOwnAccount}
		<Notice title={m.console_restriction_self()} />
	{:else if history.items !== null}
		{#if !editing}
			<div>
				<Button onclick={() => (editing = true)}>{m.console_restriction_start()}</Button>
			</div>
		{/if}
	{/if}
	{#if editing}
		<NoticeForm
			label={m.console_restriction_start()}
			visibleLegend={m.console_restriction_visible_legend()}
			visibleHint={m.console_restriction_visible_hint()}
			submitLabel={m.console_restriction_start()}
			failureTitle={m.console_restriction_failed()}
			save={restrict}
			describeFailure={(failure: ApiFailure) => describeRestrictionFailure(failure).message}
			oncancel={() => {
				editing = false;
				heading?.focus();
			}}
		/>
	{/if}
	{#if history.items !== null && history.items.length > 0}
		<h4>{m.console_restriction_history()}</h4>
	{/if}
	<CursorListView
		list={history}
		label={m.console_restriction_history()}
		failureTitle={m.console_restriction_list_failed()}
		empty={m.console_restriction_none_for_account()}
	>
		{#snippet entry(restriction: Restriction)}
			<RestrictionEntry {restriction} />
		{/snippet}
	</CursorListView>
</PanelSection>

{#if lifting}
	<LiftRestrictionDialog
		restriction={lifting}
		onlifted={finishLifting}
		onclose={() => {
			lifting = null;
			void history.reload();
		}}
	/>
{/if}

<style>
	h4 {
		margin-block-start: var(--space-3);
		font-size: var(--font-size-md);
	}

	.current {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		justify-content: space-between;
		gap: var(--space-3);
	}

	p {
		flex: 1 1 var(--size-drawer);
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}
</style>
