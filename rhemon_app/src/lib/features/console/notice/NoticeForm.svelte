<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { onMount, untrack } from 'svelte';
	import type { ApiFailure } from '#lib/api/client.ts';
	import Button from '#lib/components/ui/Button.svelte';
	import SelectField from '#lib/components/ui/SelectField.svelte';
	import TextArea from '#lib/components/ui/TextArea.svelte';
	import TextField from '#lib/components/ui/TextField.svelte';
	import { formatZonedDateTime } from '#lib/features/account-settings/format.ts';
	import { focusFirstInvalidField } from '#lib/features/auth/focus.ts';
	import FormAlert from '#lib/features/auth/FormAlert.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import {
		DEFAULT_DURATION,
		PRESET_DAYS,
		PRESETS,
		resolveEnd,
		toDateTimeInput,
		type Duration
	} from './end-time.ts';
	import {
		readRejectedField,
		validateNotice,
		type ModerationNotice,
		type NoticeErrors
	} from './notice.ts';

	interface Props {
		label: string;
		visibleLegend: string;
		visibleHint: string;
		submitLabel: string;
		failureTitle: string;
		initial?: ModerationNotice;
		save: (notice: ModerationNotice) => Promise<ApiFailure | null>;
		describeFailure: (failure: ApiFailure) => string;
		oncancel: () => void;
	}

	let {
		label,
		visibleLegend,
		visibleHint,
		submitLabel,
		failureTitle,
		initial,
		save,
		describeFailure,
		oncancel
	}: Props = $props();

	const CLOCK_INTERVAL_MS = 30_000;
	const timeZone = Intl.DateTimeFormat().resolvedOptions().timeZone;
	const initialExactEnd = untrack(() =>
		initial?.expiresAt ? toDateTimeInput(new Date(initial.expiresAt)) : ''
	);

	let form = $state<HTMLFormElement>();
	let duration = $state<Duration>(
		untrack(() => (initial ? (initial.expiresAt ? 'exact' : 'unlimited') : DEFAULT_DURATION))
	);
	let exactEnd = $state(initialExactEnd);
	let reason = $state(untrack(() => initial?.reason ?? ''));
	let internalNote = $state(untrack(() => initial?.internalNote ?? ''));
	let errors = $state.raw<NoticeErrors>({});
	let failure = $state.raw<string | null>(null);
	let saving = $state(false);
	let now = $state.raw(new Date());

	const durationOptions = $derived([
		...PRESETS.map((preset) => ({
			value: preset,
			label: m.console_notice_days({ count: PRESET_DAYS[preset] })
		})),
		{ value: 'exact' as const, label: m.console_notice_exact() },
		{ value: 'unlimited' as const, label: m.console_notice_unlimited() }
	]);
	const end = $derived(resolveEnd({ duration, exactEnd }, now));
	const endPreview = $derived(
		end.ok && end.expiresAt
			? m.console_notice_ends({ date: formatZonedDateTime(end.expiresAt) })
			: undefined
	);
	const exactHint = $derived(
		[m.console_notice_time_zone({ zone: timeZone }), endPreview].filter(Boolean).join(' ')
	);

	onMount(() => {
		form?.querySelector('select')?.focus();
		const clock = setInterval(() => (now = new Date()), CLOCK_INTERVAL_MS);
		return () => clearInterval(clock);
	});

	function keepUnchangedEnd(notice: ModerationNotice): ModerationNotice {
		const unchanged = duration === 'exact' && initial?.expiresAt && exactEnd === initialExactEnd;
		return unchanged ? { ...notice, expiresAt: initial.expiresAt } : notice;
	}

	async function submit(event: SubmitEvent) {
		event.preventDefault();
		if (saving) return;
		failure = null;
		const validation = validateNotice({ duration, exactEnd, reason, internalNote }, new Date());
		errors = validation.ok ? {} : validation.errors;
		if (!validation.ok) {
			await focusFirstInvalidField(form);
			return;
		}
		saving = true;
		const rejection = await save(keepUnchangedEnd(validation.notice));
		saving = false;
		if (rejection === null) return;
		const rejectedField = readRejectedField(rejection);
		if (rejectedField) {
			errors = rejectedField;
			await focusFirstInvalidField(form);
		} else {
			failure = describeFailure(rejection);
		}
	}
</script>

<form bind:this={form} aria-label={label} novalidate aria-busy={saving} onsubmit={submit}>
	<fieldset>
		<legend>{visibleLegend}</legend>
		<p class="hint">{visibleHint}</p>
		<SelectField
			label={m.console_notice_duration()}
			options={durationOptions}
			bind:value={duration}
			hint={duration === 'exact' ? undefined : (endPreview ?? m.console_notice_unlimited_hint())}
			error={duration === 'exact' ? undefined : errors.expires_at}
		/>
		{#if duration === 'exact'}
			<div class="exact-end">
				<TextField
					type="datetime-local"
					label={m.console_notice_exact_label()}
					bind:value={exactEnd}
					min={toDateTimeInput(now)}
					hint={exactHint}
					error={errors.expires_at}
				/>
			</div>
		{/if}
		<TextArea
			label={m.console_notice_reason()}
			bind:value={reason}
			dir="auto"
			error={errors.reason}
		/>
	</fieldset>
	<fieldset>
		<legend>{m.console_notice_internal_legend()}</legend>
		<p class="hint">{m.console_notice_internal_hint()}</p>
		<TextArea
			label={m.console_notice_internal_label()}
			bind:value={internalNote}
			dir="auto"
			error={errors.internal_note}
		/>
	</fieldset>
	{#if failure}
		<FormAlert title={failureTitle} message={failure} />
	{/if}
	<div class="actions">
		<Button type="submit" variant="primary" pending={saving}>
			{saving ? m.common_saving() : submitLabel}
		</Button>
		<Button variant="quiet" disabled={saving} onclick={oncancel}>{m.console_cancel()}</Button>
	</div>
</form>

<style>
	form {
		display: grid;
		gap: var(--space-4);
		max-inline-size: var(--size-settings-content);
	}

	fieldset {
		display: grid;
		gap: var(--space-4);
		min-inline-size: 0;
		padding: var(--space-3) var(--space-4) var(--space-4);
		border: var(--border-width-thin) solid var(--color-border);
		border-radius: var(--radius-md);
	}

	legend {
		padding-inline: var(--space-1);
		font-weight: var(--font-weight-semibold);
	}

	.hint {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	.exact-end {
		min-inline-size: 0;
	}

	.actions {
		display: flex;
		flex-wrap: wrap;
		gap: var(--space-2);
	}
</style>
