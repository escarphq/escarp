<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { onMount } from 'svelte';
	import SelectField from '#lib/components/ui/SelectField.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { CursorList } from '../cursor-list.svelte.ts';
	import CursorListView from '../CursorListView.svelte';
	import PanelSection from '../PanelSection.svelte';
	import { loadRestrictions, type Restriction, type RestrictionFilter } from './api.ts';
	import RestrictionEntry from './RestrictionEntry.svelte';

	let filter = $state<RestrictionFilter>('active');

	const list = new CursorList<Restriction>((cursor) => loadRestrictions(filter, cursor));

	onMount(() => void list.reload());

	function showFiltered() {
		list.clear();
		void list.reload();
	}
</script>

<PanelSection title={m.console_restriction_list_title()}>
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
		label={m.console_restriction_list_title()}
		failureTitle={m.console_restriction_list_failed()}
		empty={filter === 'active' ? m.console_restriction_none_active() : m.console_restriction_none()}
	>
		{#snippet entry(restriction: Restriction)}
			<RestrictionEntry {restriction} linked />
		{/snippet}
	</CursorListView>
</PanelSection>

<style>
	.filter {
		max-inline-size: var(--size-drawer);
	}
</style>
