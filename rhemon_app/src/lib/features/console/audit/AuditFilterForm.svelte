<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import Button from '#lib/components/ui/Button.svelte';
	import SelectField from '#lib/components/ui/SelectField.svelte';
	import TextField from '#lib/components/ui/TextField.svelte';
	import { focusFirstInvalidField } from '#lib/features/auth/focus.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { listActionOptions, listTargetOptions } from './actions.ts';
	import DayField from './DayField.svelte';
	import {
		createAuditQuery,
		hasAuditFilter,
		isPeriodReversed,
		normalizeAuditFilter,
		type AuditFilter
	} from './filter.ts';

	interface Props {
		filter: AuditFilter;
	}

	let { filter }: Props = $props();

	let action = $derived(filter.action);
	let actor = $derived(filter.actor);
	let targetType = $derived(filter.targetType);
	let from = $derived(filter.from);
	let until = $derived(filter.until);
	let periodError = $state<string>();
	let form = $state<HTMLFormElement>();

	async function submit(event: SubmitEvent) {
		event.preventDefault();
		const wanted = normalizeAuditFilter({ action, actor, targetType, from, until });
		periodError = isPeriodReversed(wanted) ? m.console_audit_period_reversed() : undefined;
		if (periodError) {
			await focusFirstInvalidField(form);
			return;
		}
		const query = createAuditQuery(wanted, null);
		await goto(resolve(query === '' ? '/console/audit-log' : `/console/audit-log?${query}`), {
			reset: false
		});
	}
</script>

<form
	method="get"
	novalidate
	bind:this={form}
	onsubmit={submit}
	aria-label={m.console_audit_filter()}
>
	<SelectField
		label={m.console_audit_action()}
		name="action"
		options={listActionOptions(filter.action)}
		bind:value={action}
	/>
	<TextField
		label={m.console_audit_actor()}
		name="actor"
		bind:value={actor}
		autocomplete="off"
		autocapitalize="none"
		spellcheck="false"
	/>
	<SelectField
		label={m.console_audit_target()}
		name="target_type"
		options={listTargetOptions(filter.targetType)}
		bind:value={targetType}
	/>
	<DayField label={m.console_audit_from()} name="from" bind:value={from} />
	<DayField label={m.console_audit_until()} name="until" bind:value={until} error={periodError} />
	<div class="actions">
		<Button type="submit">{m.console_audit_apply_filter()}</Button>
		{#if hasAuditFilter(filter)}
			<a href={resolve('/console/audit-log')}>{m.console_audit_clear_filter()}</a>
		{/if}
	</div>
</form>
<p>{m.console_audit_time_zone()}</p>

<style>
	form {
		display: grid;
		grid-template-columns: repeat(
			auto-fill,
			minmax(min(var(--size-settings-navigation), 100%), 1fr)
		);
		gap: var(--space-3);
		align-items: start;
	}

	.actions {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: var(--space-2) var(--space-4);
		align-self: end;
	}

	p {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}
</style>
