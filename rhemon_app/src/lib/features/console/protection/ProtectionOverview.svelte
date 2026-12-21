<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { onMount } from 'svelte';
	import SelectField from '#lib/components/ui/SelectField.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import ConsolePanel from '../ConsolePanel.svelte';
	import { CursorList } from '../cursor-list.svelte.ts';
	import CursorListView from '../CursorListView.svelte';
	import PanelSection from '../PanelSection.svelte';
	import { loadProtections, type ListedProtection, type ProtectionFilter } from './api.ts';
	import ArticleSearch from './ArticleSearch.svelte';
	import ProtectionEntryView from './ProtectionEntryView.svelte';

	let filter = $state<ProtectionFilter>('active');

	const list = new CursorList<ListedProtection>((cursor) => loadProtections(filter, cursor));

	onMount(() => void list.reload());

	function showFiltered() {
		list.clear();
		void list.reload();
	}
</script>

<ConsolePanel title={m.console_protection_title()} description={m.console_protection_explanation()}>
	<PanelSection title={m.console_protection_open_title()}>
		<ArticleSearch />
	</PanelSection>
	<PanelSection title={m.console_protection_list_title()}>
		<div class="filter">
			<SelectField
				label={m.console_filter_label()}
				options={[
					{ value: 'active', label: m.console_filter_active() },
					{ value: 'all', label: m.console_filter_all() }
				]}
				bind:value={filter}
				onchange={showFiltered}
			/>
		</div>
		<CursorListView
			{list}
			label={m.console_protection_list_title()}
			failureTitle={m.console_protection_list_failed()}
			empty={filter === 'active' ? m.console_protection_none_active() : m.console_protection_none()}
		>
			{#snippet entry(protection: ListedProtection)}
				<ProtectionEntryView {protection} article={protection.article} />
			{/snippet}
		</CursorListView>
	</PanelSection>
</ConsolePanel>

<style>
	.filter {
		max-inline-size: var(--size-drawer);
	}
</style>
