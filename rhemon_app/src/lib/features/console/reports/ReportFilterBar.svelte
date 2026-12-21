<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import Button from '#lib/components/ui/Button.svelte';
	import SelectField from '#lib/components/ui/SelectField.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import {
		ASSIGNED_TO_ME,
		ASSIGNED_TO_NOBODY,
		hasActiveFilters,
		NO_FILTERS,
		type ReportFilters
	} from './filters.ts';
	import {
		describeCategory,
		describeStatus,
		describeTargetType,
		describeUrgency
	} from './labels.ts';
	import {
		REPORT_CATEGORIES,
		REPORT_STATUSES,
		REPORT_TARGET_TYPES,
		REPORT_URGENCIES
	} from './types.ts';

	interface Props {
		filters: ReportFilters;
		extended: boolean;
		onchange: (filters: ReportFilters) => void;
	}

	let { filters, extended, onchange }: Props = $props();

	const ALL = '';

	const statusOptions = $derived([
		{ value: ALL, label: m.console_reports_filter_any_status() },
		...REPORT_STATUSES.map((value) => ({ value, label: describeStatus(value) }))
	]);
	const categoryOptions = $derived([
		{ value: ALL, label: m.console_reports_filter_any_category() },
		...REPORT_CATEGORIES.map((value) => ({ value, label: describeCategory(value) }))
	]);
	const urgencyOptions = $derived([
		{ value: ALL, label: m.console_reports_filter_any_urgency() },
		...REPORT_URGENCIES.map((value) => ({ value, label: describeUrgency(value) }))
	]);
	const assigneeOptions = $derived([
		{ value: ALL, label: m.console_reports_filter_any_assignee() },
		{ value: ASSIGNED_TO_ME, label: m.console_reports_filter_assigned_to_me() },
		{ value: ASSIGNED_TO_NOBODY, label: m.console_reports_filter_unassigned() },
		...(filters.assignedTo &&
		filters.assignedTo !== ASSIGNED_TO_ME &&
		filters.assignedTo !== ASSIGNED_TO_NOBODY
			? [{ value: filters.assignedTo, label: filters.assignedTo }]
			: [])
	]);
	const targetOptions = $derived([
		{ value: ALL, label: m.console_reports_filter_any_target() },
		...REPORT_TARGET_TYPES.map((value) => ({ value, label: describeTargetType(value) }))
	]);

	type SelectChange = Event & { currentTarget: HTMLSelectElement };

	function readsFilter<Name extends keyof ReportFilters>(name: Name) {
		return (event: SelectChange) =>
			onchange({ ...filters, [name]: event.currentTarget.value || null });
	}
</script>

<form class="filters" aria-label={m.console_reports_filters()} onsubmit={(e) => e.preventDefault()}>
	<SelectField
		label={m.console_reports_column_status()}
		options={statusOptions}
		value={filters.status ?? ALL}
		onchange={readsFilter('status')}
	/>
	{#if extended}
		<SelectField
			label={m.console_reports_column_category()}
			options={categoryOptions}
			value={filters.category ?? ALL}
			onchange={readsFilter('category')}
		/>
		<SelectField
			label={m.console_reports_column_urgency()}
			options={urgencyOptions}
			value={filters.urgency ?? ALL}
			onchange={readsFilter('urgency')}
		/>
		<SelectField
			label={m.console_reports_column_assigned()}
			options={assigneeOptions}
			value={filters.assignedTo ?? ALL}
			onchange={readsFilter('assignedTo')}
		/>
		<SelectField
			label={m.console_reports_filter_target()}
			options={targetOptions}
			value={filters.targetType ?? ALL}
			onchange={readsFilter('targetType')}
		/>
	{/if}
	{#if hasActiveFilters(filters)}
		<div class="reset">
			<Button variant="quiet" onclick={() => onchange(NO_FILTERS)}>
				{m.console_reports_filter_reset()}
			</Button>
		</div>
	{/if}
</form>

<style>
	.filters {
		display: grid;
		grid-template-columns: repeat(auto-fit, minmax(min(100%, 12rem), 1fr));
		gap: var(--space-3);
		align-items: end;
	}

	.reset {
		display: flex;
	}
</style>
