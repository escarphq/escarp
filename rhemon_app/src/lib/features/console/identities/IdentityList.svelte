<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { onMount } from 'svelte';
	import { resolve } from '$app/paths';
	import { m } from '#lib/paraglide/messages.js';
	import { formatRecordTime } from '../audit/format.ts';
	import { CursorList } from '../cursor-list.svelte.ts';
	import CursorListView from '../CursorListView.svelte';
	import PanelSection from '../PanelSection.svelte';
	import { loadIdentityPage, type ListedIdentity } from './api.ts';
	import IdentityMarks from './IdentityMarks.svelte';

	const list = new CursorList<ListedIdentity>(loadIdentityPage);

	onMount(() => void list.reload());
</script>

<PanelSection title={m.console_accounts_all_title()} description={m.console_accounts_all_text()}>
	<CursorListView
		{list}
		label={m.console_accounts_all_title()}
		failureTitle={m.console_accounts_all_failed()}
		empty={m.console_accounts_all_none()}
	>
		{#snippet entry(identity: ListedIdentity)}
			<div class="entry">
				<div class="name">
					<a href={resolve('/console/accounts/[username]', { username: identity.username })}>
						{identity.username}
					</a>
					<span class="muted"><bdi>{identity.displayName}</bdi></span>
				</div>
				<IdentityMarks {identity} />
				<p class="muted">
					{m.console_accounts_created({ time: formatRecordTime(identity.createdAt) })}
				</p>
			</div>
		{/snippet}
	</CursorListView>
</PanelSection>

<style>
	.entry {
		display: grid;
		gap: var(--space-2);
	}

	.name {
		display: flex;
		flex-wrap: wrap;
		gap: 0 var(--space-3);
		min-inline-size: 0;
		overflow-wrap: anywhere;
	}

	a {
		font-weight: var(--font-weight-medium);
	}

	.muted {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}
</style>
